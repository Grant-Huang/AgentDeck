//! 服务端入口：读环境变量、打开数据库、监听本机端口。
//!
//! 环境变量：
//! - `AGENTDECK_DATA_DIR`：数据库目录，默认 `data`
//! - `AGENTDECK_PORT`：监听端口，默认 8787（只监听 127.0.0.1，不对外）
//! - `AGENTDECK_MOM_BIN` 等：接入仿真世界（工单 03），全部变量见 `features/world/launch.rs`
//!
//! 启动失败时打印明确原因并以非 0 退出，`make up` 会把原因展示给开发者。

use agentdeck_server::app::{build_router, AppState};
use agentdeck_server::features::{cases, control, world};
use std::path::PathBuf;
use std::sync::Arc;

#[tokio::main]
async fn main() {
    let data_dir =
        PathBuf::from(std::env::var("AGENTDECK_DATA_DIR").unwrap_or_else(|_| "data".into()));
    let port: u16 = match std::env::var("AGENTDECK_PORT")
        .unwrap_or_else(|_| "8787".into())
        .parse()
    {
        Ok(p) => p,
        Err(_) => fail("AGENTDECK_PORT 不是有效的端口号"),
    };

    let mut state = match AppState::open(&data_dir) {
        Ok(s) => s,
        Err(e) => fail(&e.message),
    };
    // 接入仿真世界：配置了 MOM-MCP 才启动；失败（含指纹不一致）就停在这里并说明原因
    // 同时拿到后台控制器（工单 05）：它接管受信通道，负责调度推进与后台命令
    let mut controller = None;
    match world::launch::WorldConfig::from_env() {
        Ok(Some(cfg)) => {
            match world::launch::start_with_control(&cfg, &data_dir.join("mom")).await {
                Ok((w, c)) => {
                    state.world = w;
                    controller = Some(Arc::new(c));
                }
                Err(e) => fail(&format!("{}：{}", e.code.as_str(), e.message)),
            }
        }
        Ok(None) => println!("未配置 AGENTDECK_MOM_BIN：不接入仿真世界，世界时钟显示来源不可用"),
        Err(e) => fail(&e.message),
    }
    let state = Arc::new(state);
    // 后台控制：调度循环（每秒一拍）+ 本机管理套接字。套接字放在 0700 的专用目录里，
    // 文件本身 600；桌面没有任何控制入口（见 features/control）
    if let Some(c) = controller {
        c.clone()
            .spawn_scheduler(state.clone(), std::time::Duration::from_secs(1));
        // 案例引擎（工单 06）：世界已接入才启动，经只读通道逐虚拟分钟处理事件
        cases::spawn_engine(state.clone(), std::time::Duration::from_secs(1));
        let sock = control::socket_path(&data_dir);
        if let Err(e) = control::prepare_socket_dir(&sock) {
            fail(&format!("无法准备后台管理套接字目录：{e}"));
        }
        if let Err(e) = control::socket::serve(c, state.clone(), sock.clone()).await {
            fail(&format!("无法监听后台管理套接字 {}：{e}", sock.display()));
        }
        println!(
            "后台管理套接字：{}（用 make ctl 或 agentdeck-ctl 连接）",
            sock.display()
        );
    }

    let addr = format!("127.0.0.1:{port}");
    let listener = match tokio::net::TcpListener::bind(&addr).await {
        Ok(l) => l,
        Err(e) => fail(&format!("无法监听 {addr}：{e}（端口可能已被占用）")),
    };
    println!("服务端已启动：http://{addr}");
    if let Err(e) = axum::serve(listener, build_router(state)).await {
        fail(&format!("服务异常退出：{e}"));
    }
}

/// 打印原因并退出。
fn fail(reason: &str) -> ! {
    eprintln!("启动失败：{reason}");
    std::process::exit(1);
}
