//! 特性：后台控制命令（工单 05，风险 R3）。
//!
//! 管理员在本机用命令行（`agentdeck-ctl`）选场景、启动、停止、调速、重置仿真世界。
//! 铁律（决策 012、016，SIM_WORLD_FRAMEWORK“控制权”）：
//! - **桌面没有任何控制入口**：这里不注册任何 HTTP 路由；命令只经“本机管理套接字”
//!   （`socket.rs`，文件权限 600，只有本机登录用户连得上）。浏览器、登录态、Agent 工具面都碰不到。
//! - **每条命令都要口令**，与桌面登录同一个口令；缺口令或口令错：拒绝、留痕、世界不变。
//!   登录 cookie 不能代替口令（套接字上根本没有 cookie 这回事）。
//! - **调速、重置、选场景要确认**：先拿到一次性确认令牌（调速时同时列出全部待批准卡），
//!   再带令牌重发；令牌只对原命令有效，只能用一次，60 秒过期。
//! - 受信通道（能写的那条 MOM-MCP 连接）只由本控制器持有，用来推进时间、重置；
//!   页面读世界仍走只读通道。
//!
//! 调速比例的单位是“每秒推进的虚拟分钟数”，由本控制器的调度循环实际执行，
//! 所以首页显示的就是实际用于调度的值（决策 049）。

pub mod socket;

use crate::app::AppState;
use crate::error::{ApiError, ErrorCode};
use crate::features::auth::{password, session, store};
use crate::features::world::launch::{reopen_run, Trusted, WorldConfig};
use crate::features::world::mcp::McpClient;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

/// M1 只支持 W-A 场景（`wa-cnc`）；别的场景没有对应的站点设置，不在 M1 范围。
const SUPPORTED_SCENARIOS: [&str; 1] = ["wa-cnc"];
/// 调速上限：每秒推进的虚拟分钟数。再大就失去“看得见”的意义，也容易压垮来源。
pub const MAX_SPEED: f64 = 600.0;
/// 确认令牌有效期（秒）。
const CONFIRM_TTL_SECS: i64 = 60;
/// 口令错误后的停顿，拖慢暴力试口令。
const DENY_DELAY: Duration = Duration::from_millis(150);

/// 管理套接字的位置：数据目录下的专用子目录里（命令行程序用同一个函数找到它）。
pub fn socket_path(data_dir: &std::path::Path) -> PathBuf {
    data_dir.join("control").join("control.sock")
}

/// 创建套接字所在的目录并设为 0700：别的本机用户连目录都进不去。
pub fn prepare_socket_dir(sock: &std::path::Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let dir = sock.parent().unwrap_or_else(|| std::path::Path::new("."));
    std::fs::create_dir_all(dir)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
}

/// 一条后台命令（套接字上的一行 JSON）。
#[derive(Debug, Deserialize)]
pub struct Request {
    /// 口令：必填，缺失视为没有口令
    pub passphrase: Option<String>,
    /// 命令名：status / scenario / start / stop / speed / reset
    pub command: String,
    /// 调速比例（speed 命令用）
    pub speed: Option<f64>,
    /// 场景（scenario 命令用）
    pub scenario: Option<String>,
    /// 确认令牌（第二次发送时带上）
    pub confirm_token: Option<String>,
}

/// 等待确认的那一条命令。只存令牌的哈希，与会话令牌的做法一致。
struct Pending {
    token_hash: String,
    /// 命令的“指纹”，如 `speed:30`，令牌只对它有效
    command_key: String,
    expires_at: i64,
}

/// 控制器的可变状态，同一时刻只有一个命令或一拍调度在改它。
struct Inner {
    /// 受信连接（能写）
    trusted: McpClient,
    /// 基础运行：重置时从它派生新运行
    base_run: String,
    /// 当前运行：调度推进的就是它
    run_id: String,
    /// 最近一次确认的已提交分钟
    committed: u64,
    running: bool,
    /// 调速比例（每秒虚拟分钟）；None 表示还没设置
    speed: Option<f64>,
    /// 不足一分钟的零头，下一拍累加
    carry: f64,
    /// 已重置次数，用来生成每次不同的幂等键
    resets: u64,
    pending: Option<Pending>,
}

/// 后台控制器。
pub struct Controller {
    cfg: WorldConfig,
    work_dir: PathBuf,
    inner: Mutex<Inner>,
}

/// 统一格式的错误回包。
fn error_value(code: ErrorCode, message: impl Into<String>) -> Value {
    json!({"status": "error", "code": code.as_str(), "message": message.into()})
}

/// 把内部错误转成统一格式的回包。
fn api_error_value(e: ApiError) -> Value {
    error_value(e.code, e.message)
}

fn bad(message: impl Into<String>) -> Value {
    error_value(ErrorCode::BadRequest, message)
}

fn success(data: Value) -> Value {
    json!({"status": "success", "data": data})
}

/// 待批准卡及其剩余有效期（剩余虚拟分钟）。
/// 批准卡由后续工单（08、09）产生；现在还没有，所以是空列表。
/// 调速确认必须列出它们（决策 016），字段先固定下来，后续工单只需把这里接到案例库。
fn pending_approvals(_state: &AppState) -> Vec<Value> {
    Vec::new()
}

impl Controller {
    /// 接管受信通道，开始为后台命令服务。
    pub fn new(cfg: WorldConfig, work_dir: PathBuf, trusted: Trusted) -> Controller {
        Controller {
            cfg: cfg.clone(),
            work_dir,
            inner: Mutex::new(Inner {
                trusted: trusted.client,
                base_run: trusted.base_run,
                run_id: trusted.run_id,
                committed: 0,
                running: false,
                speed: cfg.sim_speed,
                carry: 0.0,
                resets: 0,
                pending: None,
            }),
        }
    }

    /// 关闭受信通道（不需要控制器时用）。
    pub async fn shutdown(self) {
        self.inner.into_inner().trusted.close().await;
    }

    /// 启动调度循环：运行中时，按调速比例定时让受信通道推进世界时钟。
    /// `tick` 是调度的节拍（正式运行取 1 秒；测试用更短的）。
    pub fn spawn_scheduler(self: Arc<Self>, state: Arc<AppState>, tick: Duration) {
        tokio::spawn(async move {
            let mut last = Instant::now();
            loop {
                tokio::time::sleep(tick).await;
                let dt = last.elapsed().as_secs_f64();
                last = Instant::now();
                self.advance_once(&state, dt).await;
            }
        });
    }

    /// 调度的一拍：按经过的真实时间折算要推进的虚拟分钟，整数分钟推进，零头留给下一拍。
    async fn advance_once(&self, state: &AppState, dt: f64) {
        let mut g = self.inner.lock().await;
        let (true, Some(speed)) = (g.running, g.speed) else {
            return;
        };
        g.carry += speed * dt;
        let whole = g.carry.floor();
        if whole < 1.0 {
            return;
        }
        g.carry -= whole;
        let steps = whole as u64;
        let run_id = g.run_id.clone();
        // MOM-MCP 的 advance_to 只接受“下一分钟”（已提交分钟 + 1），所以逐分钟推进；
        // 每一分钟成功提交后才算数，中途失败就停在已提交的那一分钟
        for _ in 0..steps {
            let next = g.committed + 1;
            let result = g
                .trusted
                .call_ok(
                    "advance_to",
                    json!({"run_id": run_id, "target_minute": next}),
                )
                .await;
            match result {
                Ok(v) => {
                    g.committed = v
                        .get("committed_minute")
                        .and_then(Value::as_u64)
                        .unwrap_or(next);
                }
                Err(e) => {
                    // 推进失败：停下来，不在原地反复重试；原因留痕（不含运行编号与种子）
                    g.running = false;
                    store::audit(
                        &state.core,
                        session::now(),
                        "control_error",
                        &format!("调度推进失败，已停止：{e}"),
                    );
                    eprintln!("WARN 调度推进失败，已停止：{e}");
                    return;
                }
            }
        }
    }

    /// 处理一条后台命令：先验口令，再按命令执行。返回统一格式的 JSON。
    pub async fn handle(&self, state: &AppState, req: Request) -> Value {
        let now = session::now();
        if !self
            .check_passphrase(state, req.passphrase.as_deref())
            .await
        {
            // 留痕只写命令名，不写口令（即使口令是错的）
            store::audit(
                &state.core,
                now,
                "control_denied",
                &format!("后台命令 {} 被拒绝：口令缺失或错误", req.command),
            );
            tokio::time::sleep(DENY_DELAY).await;
            return error_value(ErrorCode::ControlDenied, "口令缺失或错误，命令已拒绝");
        }
        let out = match req.command.as_str() {
            "status" => self.status().await,
            "start" => self.start().await,
            "stop" => self.stop().await,
            "speed" => self.speed(state, &req).await,
            "reset" => self.reset(state, &req, "reset", None).await,
            "scenario" => self.scenario(state, &req).await,
            other => bad(format!("不认识的命令：{other}")),
        };
        if out["status"] == "success" && req.command != "status" {
            store::audit(
                &state.core,
                now,
                "control_ok",
                &format!("后台命令 {} 已执行", req.command),
            );
        }
        out
    }

    /// 校验口令：与桌面登录用同一个哈希。还没设置口令时一律拒绝。
    async fn check_passphrase(&self, state: &AppState, pass: Option<&str>) -> bool {
        let Some(pass) = pass else { return false };
        let Ok(Some(stored)) = store::stored_hash(&state.core) else {
            return false;
        };
        let pass = pass.to_string();
        // Argon2 校验较慢，放到阻塞线程，免得卡住调度循环
        tokio::task::spawn_blocking(move || password::verify(&pass, &stored))
            .await
            .unwrap_or(false)
    }

    async fn status(&self) -> Value {
        let g = self.inner.lock().await;
        success(json!({
            "running": g.running,
            "speed": g.speed,
            "clock_minute": g.committed,
            "scenario": SUPPORTED_SCENARIOS[0],
        }))
    }

    async fn start(&self) -> Value {
        let mut g = self.inner.lock().await;
        if g.speed.is_none() {
            return bad("请先用 speed 命令设置调速比例，再启动");
        }
        g.running = true;
        success(json!({"running": true}))
    }

    async fn stop(&self) -> Value {
        self.inner.lock().await.running = false;
        success(json!({"running": false}))
    }

    /// 调速：先确认（列出待批准卡），再生效。
    async fn speed(&self, state: &AppState, req: &Request) -> Value {
        let Some(speed) = req
            .speed
            .filter(|s| s.is_finite() && *s > 0.0 && *s <= MAX_SPEED)
        else {
            return bad(format!(
                "speed 须是 0 到 {MAX_SPEED} 之间的正数（每秒推进的虚拟分钟数）"
            ));
        };
        let key = format!("speed:{speed}");
        let mut g = self.inner.lock().await;
        if let Some(ask) = Self::confirm_or_ask(
            &mut g,
            req,
            &key,
            &format!("调速到每秒 {speed} 虚拟分钟：下面这些待批准卡的剩余有效期会按新速度更快或更慢地走完，请确认"),
            Some(pending_approvals(state)),
        ) {
            return ask;
        }
        g.speed = Some(speed);
        state.world.set_speed(Some(speed));
        success(json!({"speed": speed}))
    }

    /// 选场景：M1 只有 W-A；生效等于重新打开场景，所以同样要确认。
    async fn scenario(&self, state: &AppState, req: &Request) -> Value {
        let Some(id) = req.scenario.as_deref() else {
            return bad("请指定场景，例如 scenario wa-cnc");
        };
        if !SUPPORTED_SCENARIOS.contains(&id) {
            return bad(format!(
                "M1 只支持场景 {}，不支持 {id}",
                SUPPORTED_SCENARIOS.join("、")
            ));
        }
        self.reset(state, req, "scenario", Some(format!("scenario:{id}")))
            .await
    }

    /// 重置（也用于选场景）：回到第 0 分钟，换一条新的只读连接，停止运行；调速比例保留。
    async fn reset(
        &self,
        state: &AppState,
        req: &Request,
        tag: &str,
        key: Option<String>,
    ) -> Value {
        let key = key.unwrap_or_else(|| "reset".to_string());
        let mut g = self.inner.lock().await;
        if let Some(ask) = Self::confirm_or_ask(
            &mut g,
            req,
            &key,
            "重置会让世界回到第 1 天 00:00，当前进度全部丢弃，并停止运行；请再次确认",
            None,
        ) {
            return ask;
        }
        g.resets += 1;
        let run_tag = format!("{tag}-{}", g.resets);
        let base = g.base_run.clone();
        match reopen_run(&self.cfg, &self.work_dir, &mut g.trusted, &base, &run_tag).await {
            Ok((run_id, reader, alignment)) => {
                g.run_id = run_id.clone();
                g.committed = 0;
                g.running = false;
                g.carry = 0.0;
                state.world.rebind(reader, run_id, alignment).await;
                success(json!({"clock_minute": 0, "running": false}))
            }
            Err(e) => api_error_value(e),
        }
    }

    /// 确认机制：第一次发送（没带令牌）→ 生成一次性令牌并要求确认；
    /// 第二次带正确令牌 → 放行（返回 None）；令牌不对、过期或属于别的命令 → 拒绝。
    fn confirm_or_ask(
        g: &mut Inner,
        req: &Request,
        key: &str,
        why: &str,
        approvals: Option<Vec<Value>>,
    ) -> Option<Value> {
        let now = session::now();
        match &req.confirm_token {
            None => {
                let token = match session::new_token() {
                    Ok(t) => t,
                    Err(e) => return Some(api_error_value(e)),
                };
                g.pending = Some(Pending {
                    token_hash: session::hash_token(&token),
                    command_key: key.to_string(),
                    expires_at: now + CONFIRM_TTL_SECS,
                });
                let mut v = error_value(ErrorCode::ControlConfirm, why);
                v["confirm_token"] = json!(token);
                v["expires_in_secs"] = json!(CONFIRM_TTL_SECS);
                if let Some(a) = approvals {
                    v["pending_approvals"] = json!(a);
                }
                Some(v)
            }
            Some(token) => {
                // 令牌只能用一次：不管成败，先取走
                let pending = g.pending.take();
                let ok = pending.is_some_and(|p| {
                    p.command_key == key
                        && p.expires_at > now
                        && p.token_hash == session::hash_token(token)
                });
                if ok {
                    None
                } else {
                    Some(bad(
                        "确认令牌无效、已过期、已用过，或不属于这条命令；请重新发起命令",
                    ))
                }
            }
        }
    }
}
