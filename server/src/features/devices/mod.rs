//! 特性：设备矩阵（工单 04，风险 R1）。
//!
//! 接口（要求登录，只读）：`GET /api/devices`
//! 回包：24 台设备按机型分组，每台带状态；8 种状态的图例；`source` 与 `mocks`
//! 明确说明设备清单和状态目前是 Mock（见 `mock.rs`），页面据此标“模拟数据”。
//!
//! 来源不可用时的表现与 03 一致：世界的只读通道读不到，就返回同一个统一错误码
//! `E_WORLD_UNAVAILABLE`。这里复用 `world` 特性的判断，不重复实现。

pub mod mock;

use crate::app::AppState;
use crate::error::{ApiError, ErrorCode};
use crate::features::auth::guard;
use axum::extract::State;
use axum::middleware::from_fn;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{json, Value};
use std::sync::Arc;

/// 本特性的路由；由 `features::router` 追加一行挂载。
pub fn routes() -> Router<Arc<AppState>> {
    let protected = Router::new()
        .route("/api/devices", get(devices))
        .route_layer(from_fn(guard::require_login));
    Router::new().merge(protected)
}

async fn devices(State(state): State<Arc<AppState>>) -> Result<Json<Value>, ApiError> {
    // 与 03 一致：只读通道读不到世界，设备矩阵同样显示来源不可用
    if let Err(reason) = state.world.read_clock().await {
        return Err(ApiError::new(
            ErrorCode::WorldUnavailable,
            format!("仿真世界来源不可用：{reason}"),
        ));
    }
    let groups: Vec<Value> = mock::roster()
        .iter()
        .map(|g| {
            json!({
                "kind": g.kind,
                "label": g.label,
                "devices": g.devices.iter().map(|d| json!({"id": d.id, "state": d.state})).collect::<Vec<_>>(),
            })
        })
        .collect();
    Ok(Json(json!({
        "status": "success",
        "data": {
            // 数据来源：目前清单与状态都是 Mock
            "source": {"roster": "mock", "states": "mock"},
            "mocks": mock::MOCKS.iter().map(|m| json!({"id": m.id, "what": m.what, "mom_mcp": m.mom_mcp})).collect::<Vec<_>>(),
            "states": mock::STATES.iter().map(|(id, label)| json!({"id": id, "label": label})).collect::<Vec<_>>(),
            "groups": groups,
        }
    })))
}
