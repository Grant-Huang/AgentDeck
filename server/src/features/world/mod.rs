//! 特性：仿真世界时钟（工单 03，风险 R2）。
//!
//! 接口（全部要求登录，且全部只读——这里没有任何能改世界的接口）：
//! - `GET /api/world/clock`          世界时钟（第几天几点）、仿真标识、调速比例、指纹对齐状态
//! - `GET /api/world/capabilities`   能力目录里登记的世界读能力（字段、频率、粒度）
//!
//! 数据来源：MOM-MCP 的**只读通道**（`get_run.clock`），不是夹具、不是编造值。
//! 每次读取都在核心库留痕（`world_read_audit`，不含种子、运行编号、指纹）。
//! 调速比例取宿主自己的调度配置；取不到就是“未知”，不填成 1 倍（决策 049）。
//! 来源不可用时返回统一错误码 `E_WORLD_UNAVAILABLE`，页面其余部分不受影响。

pub mod catalog;
pub mod launch;
pub mod mcp;
pub mod store;

use crate::app::AppState;
use crate::error::{ApiError, ErrorCode};
use crate::features::auth::guard;
use crate::features::auth::session;
use axum::extract::State;
use axum::middleware::from_fn;
use axum::routing::get;
use axum::{Json, Router};
use mcp::McpClient;
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::Mutex;

/// 场景指纹的核对结果（决策 049）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alignment {
    /// 实际指纹与期望值一致
    Aligned,
    /// 受信回执里没有指纹：如实记录，不算已对齐
    FingerprintMissing,
    /// 没有配置期望值，无法比较：如实记录，不算已对齐
    NotChecked,
}

impl Alignment {
    /// 对外的状态字符串。
    pub fn as_str(self) -> &'static str {
        match self {
            Alignment::Aligned => "aligned",
            Alignment::FingerprintMissing => "fingerprint_missing",
            Alignment::NotChecked => "not_checked",
        }
    }
}

/// 已绑定的只读连接：一个子进程 + 它唯一绑定的运行。
struct Reader {
    client: McpClient,
    run_id: String,
}

/// 共享状态里的世界部分。`disabled()` 表示没有接入仿真世界。
/// 只读连接与调速比例都可以在运行中被后台控制命令更换（重置会换新的运行）。
pub struct WorldState {
    /// 当前绑定的只读连接；None 表示未接入
    reader: Mutex<Option<Reader>>,
    alignment: std::sync::Mutex<Alignment>,
    /// 调速比例（每秒推进的虚拟分钟数）；None 表示未知
    sim_speed: std::sync::Mutex<Option<f64>>,
}

impl WorldState {
    /// 没有接入仿真世界（没配置 MOM-MCP）。
    pub fn disabled() -> WorldState {
        WorldState {
            reader: Mutex::new(None),
            alignment: std::sync::Mutex::new(Alignment::NotChecked),
            sim_speed: std::sync::Mutex::new(None),
        }
    }

    /// 已接入：持有只读连接与它绑定的运行。
    pub fn connected(
        client: McpClient,
        run_id: String,
        alignment: Alignment,
        sim_speed: Option<f64>,
    ) -> WorldState {
        WorldState {
            reader: Mutex::new(Some(Reader { client, run_id })),
            alignment: std::sync::Mutex::new(alignment),
            sim_speed: std::sync::Mutex::new(sim_speed),
        }
    }

    /// 当前调速比例（取不到为 None，页面显示“未知”）。
    pub fn speed(&self) -> Option<f64> {
        *self.sim_speed.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 后台控制命令改了调速比例后调用，让首页显示实际用于调度的值。
    pub fn set_speed(&self, speed: Option<f64>) {
        *self.sim_speed.lock().unwrap_or_else(|e| e.into_inner()) = speed;
    }

    /// 当前指纹核对结果。
    pub fn alignment(&self) -> Alignment {
        *self.alignment.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 重置后换绑到新运行：旧的只读连接随之丢弃（子进程被回收）。
    pub async fn rebind(&self, client: McpClient, run_id: String, alignment: Alignment) {
        *self.reader.lock().await = Some(Reader { client, run_id });
        *self.alignment.lock().unwrap_or_else(|e| e.into_inner()) = alignment;
    }

    /// 测试专用：经只读通道直接调用任意工具，用来证明“别的运行读不到、写工具不可见”。
    /// 通道本身只读（由 MOM-MCP 保证），这里不对页面开放。
    #[doc(hidden)]
    pub async fn raw_call_for_tests(&self, name: &str, args: Value) -> Result<Value, String> {
        let mut guard = self.reader.lock().await;
        let Some(r) = guard.as_mut() else {
            return Err("尚未接入仿真世界".to_string());
        };
        r.client.call_tool(name, args).await
    }

    /// 经只读通道读一次 `get_run`，返回 (世界分钟, 场景标识, 场景版本)。
    /// 任何问题都转成说明文字（不含运行编号等内部信息）。
    pub async fn read_clock(&self) -> Result<(u64, String, u64), String> {
        let mut guard = self.reader.lock().await;
        let Some(r) = guard.as_mut() else {
            return Err("尚未接入仿真世界（未配置 MOM-MCP）".to_string());
        };
        let run_id = r.run_id.clone();
        let v = r
            .client
            .call_tool("get_run", json!({"run_id": run_id}))
            .await?;
        if v.get("ok").and_then(Value::as_bool) != Some(true) {
            let code = v.get("code").and_then(Value::as_str).unwrap_or("未知");
            return Err(format!("只读通道拒绝读取，错误码 {code}"));
        }
        // 读数必须是真实的非负整数；缺失或类型不对一律当作来源无效，不猜
        let minute = v
            .get("clock")
            .and_then(Value::as_u64)
            .ok_or("读数里没有有效的世界时钟")?;
        let scenario = v
            .get("scenario_id")
            .and_then(Value::as_str)
            .unwrap_or("未知")
            .to_string();
        let version = v.get("version").and_then(Value::as_u64).unwrap_or(0);
        Ok((minute, scenario, version))
    }
}

/// 本特性的路由；由 `features::router` 追加一行挂载。
pub fn routes() -> Router<Arc<AppState>> {
    let protected = Router::new()
        .route("/api/world/clock", get(clock))
        .route("/api/world/capabilities", get(capabilities))
        .route_layer(from_fn(guard::require_login));
    Router::new().merge(protected)
}

/// 虚拟分钟换算成（第几天，几点，几分）。第 0 分钟是第 1 天 00:00。
pub fn day_clock(minute: u64) -> (u64, u64, u64) {
    (minute / 1440 + 1, minute % 1440 / 60, minute % 60)
}

async fn clock(State(state): State<Arc<AppState>>) -> Result<Json<Value>, ApiError> {
    let now = session::now();
    match state.world.read_clock().await {
        Ok((minute, scenario, version)) => {
            store::record_read(&state.core, now, "get_run", true, Some(minute), "ok");
            let (day, hour, min) = day_clock(minute);
            Ok(Json(json!({
                "status": "success",
                "data": {
                    // 仿真标识：这个世界是仿真的（连接器标准第 6 条）
                    "simulated": true,
                    "scenario": scenario,
                    "scenario_version": version,
                    "clock": {"minute": minute, "day": day, "hour": hour, "minute_of_hour": min},
                    // 调速比例取不到就是 null，由页面显示“未知”
                    "speed_ratio": state.world.speed(),
                    "alignment": state.world.alignment().as_str(),
                }
            })))
        }
        Err(reason) => {
            store::record_read(&state.core, now, "get_run", false, None, &reason);
            Err(ApiError::new(
                ErrorCode::WorldUnavailable,
                format!("仿真世界来源不可用：{reason}"),
            ))
        }
    }
}

async fn capabilities() -> Json<Value> {
    let list: Vec<Value> = catalog::ALL.iter().map(|c| catalog::to_json(c)).collect();
    Json(json!({"status": "success", "data": {"capabilities": list}}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 虚拟分钟换算成第几天几点() {
        assert_eq!(day_clock(0), (1, 0, 0));
        assert_eq!(day_clock(59), (1, 0, 59));
        assert_eq!(day_clock(60), (1, 1, 0));
        assert_eq!(day_clock(1439), (1, 23, 59));
        assert_eq!(day_clock(1440), (2, 0, 0));
        assert_eq!(day_clock(1440 * 3 + 125), (4, 2, 5));
    }
}
