//! 特性：案例（工单 06，风险 R2）——事件分级、建案、看板接口。
//!
//! 接口（要求登录；只读，建案只由引擎做，没有“手工建案”入口）：
//! - `GET /api/cases`          待决定案例，按看板顺序：级别优先，同级剩余时限升序
//! - `GET /api/cases/metrics`  引擎每虚拟分钟处理耗时的度量（decisions/036 预算 20 毫秒）
//!
//! 数据流：后台控制器推进世界时钟 → 本特性的引擎循环经只读通道读世界分钟 →
//! 每个虚拟分钟向事件源要事件（MOM-MCP R3 交付前是 `mock.rs` 的固定剧本）→
//! `engine::process_events` 判级并建案（模式库，同一事务写案例与判级日志）→
//! 页面从这里读。世界不可用（未接入或通道出错）时循环空转，页面列表为空。

pub mod engine;
pub mod mock;
pub mod store;

use crate::app::AppState;
use crate::error::ApiError;
use crate::features::auth::guard;
use axum::extract::State;
use axum::middleware::from_fn;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

/// 本特性的路由；由 `features::router` 追加一行挂载。
pub fn routes() -> Router<Arc<AppState>> {
    let protected = Router::new()
        .route("/api/cases", get(list_cases))
        .route("/api/cases/metrics", get(case_metrics))
        .route_layer(from_fn(guard::require_login));
    Router::new().merge(protected)
}

/// 待决定案例列表。世界分钟取引擎最近读到的值（度量里缓存）：
/// 引擎没跑过（未接入世界）时为 null，剩余时限与超时也都是 null，页面显示“未知”。
async fn list_cases(State(state): State<Arc<AppState>>) -> Result<Json<serde_json::Value>, ApiError> {
    let world_minute = store::METRICS.to_json()["last_world_minute"]
        .as_u64();
    let cases = store::list_open(&state.mode)?;
    let list: Vec<serde_json::Value> =
        cases.iter().map(|c| c.to_json(world_minute)).collect();
    Ok(Json(json!({
        "status": "success",
        "data": { "cases": list, "world_minute": world_minute },
    })))
}

/// 引擎度量。
async fn case_metrics() -> Json<serde_json::Value> {
    Json(json!({
        "status": "success",
        "data": store::METRICS.to_json(),
    }))
}

/// 启动引擎循环（只在仿真世界已接入时由 `main` 调用）。
/// `tick` 是轮询节拍（正式运行 1 秒；世界 1:15 速度下一拍约 15 个虚拟分钟）。
pub fn spawn_engine(state: Arc<AppState>, tick: Duration) {
    tokio::spawn(async move {
        // 重启后从案例库已有的最大建立时刻继续：中间分钟漏掉的案例按幂等键补建
        let mut last = store::max_created_minute(&state.mode).unwrap_or(None).unwrap_or(0);
        loop {
            tokio::time::sleep(tick).await;
            // 只读通道读世界分钟（与页面同一个连接；03 会对每次读取留痕）
            let Ok((minute, scenario, _version)) = state.world.read_clock().await else {
                continue; // 世界不可用：这一拍不处理，下一拍再试
            };
            if minute <= last {
                // 没有新分钟（或世界被重置回了更早的时刻——重置后旧案例的去留
                // 见 PR 描述“待确认”，这里先把游标归零，避免永远追不上）
                if minute < last {
                    last = minute;
                }
                continue;
            }
            // 逐虚拟分钟处理（验收项：“引擎每虚拟分钟处理耗时有度量输出”）
            for m in (last + 1)..=minute {
                let started = std::time::Instant::now();
                let events = mock::events_for(m);
                match engine::process_events(&state.mode, &scenario, m, &events) {
                    Ok(_s) => store::METRICS.record_tick(started, m),
                    // 写库失败不中断循环：下一拍重试同一分钟（幂等键保证不会重建）
                    Err(e) => eprintln!("WARN 案例引擎处理第 {m} 分钟失败：{}", e.message),
                }
            }
            last = minute;
        }
    });
}
