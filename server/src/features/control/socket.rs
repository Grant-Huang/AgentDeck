//! 本机管理套接字：后台控制命令的唯一入口（工单 05）。
//!
//! 为什么用套接字而不是 HTTP：HTTP 端口浏览器和登录态都能碰到，而决策 012、016 要求
//! “桌面没有任何控制入口”“Agent 工具面不提供这些操作”。Unix 套接字是一个文件，
//! 权限设成 600，只有本机的同一个登录用户连得上；浏览器连不上，Agent 工具面也不会走到这里。
//! 协议：每个连接发一行 JSON（见 `Request`），收一行 JSON，然后关闭。

use super::{error_value, Controller, Request};
use crate::app::AppState;
use crate::error::ErrorCode;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::task::JoinHandle;

/// 一条命令的最大字节数。命令只有几十字节，超长一律拒绝，防止被塞满内存。
const MAX_LINE: u64 = 4096;

/// 在 `path` 上开始监听，返回监听任务（调用 `abort` 即可停止）。
/// 绑定成功、权限设好之后才返回，所以调用方拿到句柄时套接字已经可用。
pub async fn serve(
    controller: Arc<Controller>,
    state: Arc<AppState>,
    path: PathBuf,
) -> std::io::Result<JoinHandle<()>> {
    // 上次异常退出可能留下旧文件，清掉再绑
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path)?;
    // 只有本人可读写
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    Ok(tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                continue;
            };
            let (c, s) = (controller.clone(), state.clone());
            tokio::spawn(async move {
                if let Err(e) = handle_connection(c, s, stream).await {
                    eprintln!("WARN 管理套接字连接出错：{e}");
                }
            });
        }
    }))
}

/// 处理一个连接：读一行，执行，回一行。
async fn handle_connection(
    controller: Arc<Controller>,
    state: Arc<AppState>,
    stream: UnixStream,
) -> std::io::Result<()> {
    let (read, mut write) = stream.into_split();
    let mut line = String::new();
    BufReader::new(read.take(MAX_LINE))
        .read_line(&mut line)
        .await?;
    let reply = match serde_json::from_str::<Request>(&line) {
        Ok(req) => controller.handle(&state, req).await,
        // 连命令都解析不出来：同样要留痕（经 handle 里的口令校验做不到，这里直接拒绝）
        Err(_) => {
            crate::features::auth::store::audit(
                &state.core,
                crate::features::auth::session::now(),
                "control_denied",
                "收到无法解析的后台命令，已拒绝",
            );
            error_value(ErrorCode::ControlDenied, "命令格式不对或缺少口令，已拒绝")
        }
    };
    let mut out = reply.to_string();
    out.push('\n');
    write.write_all(out.as_bytes()).await?;
    write.shutdown().await
}
