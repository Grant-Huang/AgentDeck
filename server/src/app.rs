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
    /// 允许出现在 Host / Origin 里的端口：服务端自己的端口，以及开发时前端页面的端口
    pub allowed_ports: Vec<u16>,
    /// 云端模型接口配置（工单 15）。环境变量没配齐时是 None，聊天接口据此报
    /// E_MODEL_NOT_CONFIGURED；测试直接改这个字段注入配置，避免环境变量互相干扰。
    pub model: Option<crate::features::chat::model::ModelConfig>,
    /// 仿真世界的只读连接（工单 03）。默认未接入；`main` 在启动时按环境变量接入，
    /// 测试直接改这个字段注入。
    pub world: crate::features::world::WorldState,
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
            allowed_ports: vec![
                env_port("AGENTDECK_PORT", 8787),
                env_port("AGENTDECK_WEB_PORT", 5173),
            ],
            model: crate::features::chat::model::ModelConfig::from_env(),
            world: crate::features::world::WorldState::disabled(),
        })
    }
}

/// 读端口环境变量，没设置或不合法就用默认值。
fn env_port(name: &str, default: u16) -> u16 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// 构造总路由（测试与正式运行共用）。
pub fn build_router(state: Arc<AppState>) -> Router {
    features::router()
        .fallback(|| async { ApiError::new(ErrorCode::NotFound, "接口不存在") })
        // Host 校验在所有处理之前：非法 Host 一律 403（工单 02）
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            features::auth::guard::host_guard,
        ))
        .with_state(state)
}
