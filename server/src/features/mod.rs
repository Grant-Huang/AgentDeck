//! 特性目录：每个特性一个子模块，只往自己的子模块加文件。
//! 共享注册点：新增特性时，只在下面 `router` 里**追加一行** `.merge(...)`，不要改别的行。

pub mod analysis;
pub mod auth;
pub mod cases;
pub mod chat;
pub mod control;
pub mod devices;
pub mod health;
pub mod world;

use crate::app::AppState;
use axum::Router;
use std::sync::Arc;

/// 汇总所有特性的路由。
pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .merge(health::routes())
        .merge(auth::routes())
        .merge(chat::routes())
        .merge(world::routes())
        .merge(devices::routes())
        .merge(cases::routes())
        .merge(analysis::routes())
}
