//! 特性：健康检查 `/api/health`（骨架的“往返证明”）。
//!
//! 页面显示服务端版本与两个库的版本；库的版本和“kind”都是真的从数据库读出来的，
//! 所以页面能显示，就说明 前端 → 服务端 → 数据库 整条路走通了。

use crate::app::AppState;
use crate::db::Db;
use crate::error::ApiError;
use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{json, Value};
use std::sync::Arc;

/// 本特性的路由；由 `features::router` 追加一行挂载。
pub fn routes() -> Router<Arc<AppState>> {
    Router::new().route("/api/health", get(health))
}

/// 读一个库的版本信息。`kind` 从 meta 表真实读出，作为往返证据。
fn db_info(db: &Db) -> Result<Value, ApiError> {
    let kind: String = db.read(|c| {
        c.query_row("SELECT value FROM meta WHERE key = 'kind'", [], |r| {
            r.get(0)
        })
    })?;
    Ok(json!({
        "kind": kind,
        "version": db.version(),
        "schema_ahead": db.is_schema_ahead(),
    }))
}

async fn health(State(state): State<Arc<AppState>>) -> Result<Json<Value>, ApiError> {
    Ok(Json(json!({
        "status": "success",
        "data": {
            "server_version": env!("CARGO_PKG_VERSION"),
            "core_db": db_info(&state.core)?,
            "mode_db": db_info(&state.mode)?,
        }
    })))
}
