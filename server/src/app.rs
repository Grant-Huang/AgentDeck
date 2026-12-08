//! 应用装配：共享状态与总路由。

use crate::db::{migrations, Db};
use crate::error::{ApiError, ErrorCode};
use crate::features;
use axum::Router;
use std::path::Path;
use std::sync::Arc;

/// 所有请求共享的状态：两个库。
pub struct AppState {
    /// 核心库（DESIGN 的“主库”）
    pub core: Db,
    /// 模式库
    pub mode: Db,
}

impl AppState {
    /// 在数据目录里打开（必要时创建）两个库并自动迁移。
    pub fn open(data_dir: &Path) -> Result<AppState, ApiError> {
        std::fs::create_dir_all(data_dir).map_err(|e| {
            ApiError::internal(format!("无法创建数据目录 {}：{e}", data_dir.display()))
        })?;
        Ok(AppState {
            core: Db::open(
                &data_dir.join("core.db"),
                "core",
                migrations::CORE_MIGRATIONS,
            )?,
            mode: Db::open(
                &data_dir.join("mode.db"),
                "mode",
                migrations::MODE_MIGRATIONS,
            )?,
        })
    }
}

/// 构造总路由（测试与正式运行共用）。
pub fn build_router(state: Arc<AppState>) -> Router {
    features::router()
        .fallback(|| async { ApiError::new(ErrorCode::NotFound, "接口不存在") })
        .with_state(state)
}
