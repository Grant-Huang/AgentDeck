//! 最小的 MCP 客户端：把 MOM-MCP 当子进程启动，通过标准输入输出说话。
//!
//! MCP（模型上下文协议）在这里的用法很简单：每行一条 JSON-RPC 消息。
//! 流程固定三步：先发 `initialize` 请求，再发 `notifications/initialized` 通知，
//! 之后用 `tools/call` 调用工具。回包里的业务结果在 `structuredContent`。
//!
//! 本模块只负责“说话”，不关心业务；业务编排在 `launch.rs`。
//! 安全约定：错误说明里**不放**调用参数（参数里可能有种子），也不转发子进程的标准错误输出。

use serde_json::{json, Value};
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::time::timeout;

/// 单次请求的最长等待时间。MOM-MCP 本机回应是毫秒级，超过说明它卡住或已退出。
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// 与一个 MOM-MCP 子进程的会话。丢弃时子进程会被杀掉（`kill_on_drop`）。
pub struct McpClient {
    /// 持有子进程句柄，保证它活着、丢弃时被回收
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next_id: u64,
}

impl McpClient {
    /// 启动子进程并完成握手。`args` 原样传给可执行文件。
    pub async fn spawn(program: &Path, args: &[String]) -> Result<McpClient, String> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            // 子进程的日志可能含运行细节，直接丢弃，不进入我们的日志
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("无法启动 MOM-MCP（{}）：{e}", program.display()))?;
        let stdin = child.stdin.take().ok_or("取不到 MOM-MCP 的标准输入")?;
        let stdout = child.stdout.take().ok_or("取不到 MOM-MCP 的标准输出")?;
        let mut client = McpClient {
            child,
            stdin,
            stdout: BufReader::new(stdout),
            next_id: 0,
        };
        client
            .request(
                "initialize",
                json!({
                    "protocolVersion": "2025-06-18",
                    "capabilities": {},
                    "clientInfo": {"name": "agentdeck", "version": env!("CARGO_PKG_VERSION")},
                }),
            )
            .await?;
        client
            .send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
            .await?;
        Ok(client)
    }

    /// 写一行 JSON。
    async fn send(&mut self, message: &Value) -> Result<(), String> {
        let mut line = message.to_string();
        line.push('\n');
        self.stdin
            .write_all(line.as_bytes())
            .await
            .map_err(|e| format!("写入 MOM-MCP 失败：{e}"))?;
        self.stdin
            .flush()
            .await
            .map_err(|e| format!("写入 MOM-MCP 失败：{e}"))
    }

    /// 发一个请求并等对应编号的回包（跳过中途出现的通知）。返回 `result` 部分。
    async fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.next_id += 1;
        let id = self.next_id;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
            .await?;
        let reply = timeout(REQUEST_TIMEOUT, self.read_reply(id))
            .await
            .map_err(|_| format!("MOM-MCP 超过 {} 秒没有回应", REQUEST_TIMEOUT.as_secs()))??;
        if let Some(err) = reply.get("error") {
            // 只取协议层的错误说明，不转发其他内容
            let msg = err.get("message").and_then(Value::as_str).unwrap_or("未知");
            return Err(format!("MOM-MCP 协议错误：{msg}"));
        }
        reply
            .get("result")
            .cloned()
            .ok_or_else(|| "MOM-MCP 回包缺少 result".to_string())
    }

    /// 一直读到编号为 `id` 的回包。
    async fn read_reply(&mut self, id: u64) -> Result<Value, String> {
        loop {
            let mut line = String::new();
            let n = self
                .stdout
                .read_line(&mut line)
                .await
                .map_err(|e| format!("读取 MOM-MCP 失败：{e}"))?;
            if n == 0 {
                return Err("MOM-MCP 已退出（通道关闭）".to_string());
            }
            let Ok(msg) = serde_json::from_str::<Value>(&line) else {
                continue; // 不是 JSON 的行忽略
            };
            if msg.get("id").and_then(Value::as_u64) == Some(id) {
                return Ok(msg);
            }
        }
    }

    /// 调用一个工具，返回业务结果（`structuredContent`）。
    /// 注意：业务上的失败（`ok:false`）也是 `Ok`，由调用方按 `ok`/`code` 判断；
    /// 这里的 `Err` 只表示通道或协议层出错。
    pub async fn call_tool(&mut self, name: &str, arguments: Value) -> Result<Value, String> {
        let result = self
            .request("tools/call", json!({"name": name, "arguments": arguments}))
            .await?;
        if result.get("isError").and_then(Value::as_bool) == Some(true) {
            return Err(format!("工具 {name} 返回了协议级错误"));
        }
        match result.get("structuredContent") {
            Some(v) => Ok(v.clone()),
            None => Err(format!("工具 {name} 的回包缺少结构化结果")),
        }
    }

    /// 调用工具并要求业务成功（`ok:true`）；失败时只返回其错误码，不带其他字段。
    pub async fn call_ok(&mut self, name: &str, arguments: Value) -> Result<Value, String> {
        let v = self.call_tool(name, arguments).await?;
        if v.get("ok").and_then(Value::as_bool) == Some(true) {
            Ok(v)
        } else {
            let code = v.get("code").and_then(Value::as_str).unwrap_or("未知");
            Err(format!("工具 {name} 失败，错误码 {code}"))
        }
    }

    /// 礼貌地结束：关闭标准输入让子进程自己退出，再等它收尾。
    pub async fn close(mut self) {
        let _ = self.stdin.shutdown().await;
        drop(self.stdin);
        let _ = timeout(Duration::from_secs(3), self.child.wait()).await;
        // 没退出的由 kill_on_drop 兜底
    }
}
