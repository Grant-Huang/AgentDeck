//! 统一错误：所有接口的错误都用同一种 JSON 形状返回。
//!
//! 形状：`{"status":"error","code":"E_xxx","message":"人能读懂的说明"}`。
//! 错误码只在 `docs/registers/ERROR_CODES.md` 登记一次；本文件的 `ErrorCode::ALL`
//! 必须与登记表完全一致，否则下面的测试会失败（防止代码和文档对不上）。

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

/// 错误码。新增时：1) 加枚举项 2) 加入 `ALL` 3) 在 ERROR_CODES.md 登记。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    /// 执行组全部成员不可用（后续工单使用）
    RouteNoAgent,
    /// 本机 HTTP 的 Host 不合法或端口不一致（后续工单使用）
    HttpHost,
    /// 请求参数不合法
    BadRequest,
    /// 找不到资源
    NotFound,
    /// 数据库比本程序更新，禁止写入
    DbSchemaAhead,
    /// 未预料的内部错误
    Internal,
    /// 未登录或登录已失效（工单 02）
    AuthRequired,
    /// 口令错误（工单 02）
    AuthBadPassphrase,
    /// 还没有设置口令，需先设置（工单 02）
    AuthNotSet,
    /// 口令已设置，不能重复设置（工单 02）
    AuthAlreadySet,
    /// 请求的 Origin 不合法或缺失（工单 02）
    AuthOrigin,
    /// 模型接口未配置：缺环境变量（工单 15）
    ModelNotConfigured,
    /// 云端模型请求失败或返回错误（工单 15）
    ModelUpstream,
    /// 仿真世界的只读来源不可用：未接入、通道出错或读数无效（工单 03）
    WorldUnavailable,
    /// 启动时场景指纹与期望值不一致，已停在发布只读绑定之前（工单 03，不经 HTTP）
    WorldFingerprint,
    /// 调用的分析没有登记进分析目录（工单 13）
    AnalysisNotRegistered,
    /// 请求的图类型不在图表能力卡白名单里（工单 13）
    ChartNotRegistered,
    /// 统计与来源账对账不一致，拒绝出数（工单 13）
    AnalysisReconcile,
    /// 后台控制命令没有口令或口令错误，已拒绝并留痕（工单 05，只经本机管理套接字，不经 HTTP）
    ControlDenied,
    /// 后台控制命令需要先确认：回包带确认令牌与待批准卡（工单 05，不经 HTTP）
    ControlConfirm,
}

impl ErrorCode {
    /// 全部错误码，登记表的“唯一对照物”。
    pub const ALL: [ErrorCode; 20] = [
        ErrorCode::RouteNoAgent,
        ErrorCode::HttpHost,
        ErrorCode::BadRequest,
        ErrorCode::NotFound,
        ErrorCode::DbSchemaAhead,
        ErrorCode::Internal,
        ErrorCode::AuthRequired,
        ErrorCode::AuthBadPassphrase,
        ErrorCode::AuthNotSet,
        ErrorCode::AuthAlreadySet,
        ErrorCode::AuthOrigin,
        ErrorCode::ModelNotConfigured,
        ErrorCode::ModelUpstream,
        ErrorCode::WorldUnavailable,
        ErrorCode::WorldFingerprint,
        ErrorCode::AnalysisNotRegistered,
        ErrorCode::ChartNotRegistered,
        ErrorCode::AnalysisReconcile,
        ErrorCode::ControlDenied,
        ErrorCode::ControlConfirm,
    ];

    /// 错误码字符串（对外可见）。
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorCode::RouteNoAgent => "E_ROUTE_NO_AGENT",
            ErrorCode::HttpHost => "E_HTTP_HOST",
            ErrorCode::BadRequest => "E_BAD_REQUEST",
            ErrorCode::NotFound => "E_NOT_FOUND",
            ErrorCode::DbSchemaAhead => "E_DB_SCHEMA_AHEAD",
            ErrorCode::Internal => "E_INTERNAL",
            ErrorCode::AuthRequired => "E_AUTH_REQUIRED",
            ErrorCode::AuthBadPassphrase => "E_AUTH_BAD_PASSPHRASE",
            ErrorCode::AuthNotSet => "E_AUTH_NOT_SET",
            ErrorCode::AuthAlreadySet => "E_AUTH_ALREADY_SET",
            ErrorCode::AuthOrigin => "E_AUTH_ORIGIN",
            ErrorCode::ModelNotConfigured => "E_MODEL_NOT_CONFIGURED",
            ErrorCode::ModelUpstream => "E_MODEL_UPSTREAM",
            ErrorCode::WorldUnavailable => "E_WORLD_UNAVAILABLE",
            ErrorCode::WorldFingerprint => "E_WORLD_FINGERPRINT",
            ErrorCode::AnalysisNotRegistered => "E_ANALYSIS_NOT_REGISTERED",
            ErrorCode::ChartNotRegistered => "E_CHART_NOT_REGISTERED",
            ErrorCode::AnalysisReconcile => "E_ANALYSIS_RECONCILE",
            ErrorCode::ControlDenied => "E_CONTROL_DENIED",
            ErrorCode::ControlConfirm => "E_CONTROL_CONFIRM",
        }
    }

    /// 对应的 HTTP 状态码；`None` 表示不经 HTTP 返回（登记表里写“—”）。
    pub fn http_status(self) -> Option<u16> {
        match self {
            ErrorCode::RouteNoAgent => None,
            ErrorCode::HttpHost => Some(403),
            ErrorCode::BadRequest => Some(400),
            ErrorCode::NotFound => Some(404),
            ErrorCode::DbSchemaAhead => Some(409),
            ErrorCode::Internal => Some(500),
            ErrorCode::AuthRequired => Some(401),
            ErrorCode::AuthBadPassphrase => Some(401),
            ErrorCode::AuthNotSet => Some(409),
            ErrorCode::AuthAlreadySet => Some(409),
            ErrorCode::AuthOrigin => Some(403),
            ErrorCode::ModelNotConfigured => Some(503),
            ErrorCode::ModelUpstream => Some(502),
            ErrorCode::WorldUnavailable => Some(503),
            ErrorCode::WorldFingerprint => None,
            ErrorCode::AnalysisNotRegistered => Some(404),
            ErrorCode::ChartNotRegistered => Some(404),
            ErrorCode::AnalysisReconcile => Some(409),
            ErrorCode::ControlDenied => None,
            ErrorCode::ControlConfirm => None,
        }
    }
}

/// 接口层统一错误类型：错误码 + 说明。
#[derive(Debug)]
pub struct ApiError {
    pub code: ErrorCode,
    pub message: String,
}

impl ApiError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        ApiError {
            code,
            message: message.into(),
        }
    }

    /// 内部错误的快捷写法（数据库出错等）。说明里不放敏感信息。
    pub fn internal(message: impl Into<String>) -> Self {
        ApiError::new(ErrorCode::Internal, message)
    }
}

impl From<rusqlite::Error> for ApiError {
    fn from(e: rusqlite::Error) -> Self {
        ApiError::internal(format!("数据库操作失败：{e}"))
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        // 没有 HTTP 状态的错误码（“—”）万一走到这里，按 500 处理
        let status = StatusCode::from_u16(self.code.http_status().unwrap_or(500))
            .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let body = json!({
            "status": "error",
            "code": self.code.as_str(),
            "message": self.message,
        });
        (status, Json(body)).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// 读取登记表，得到 错误码 -> HTTP 状态（“—” 记为 None）。
    fn registered() -> BTreeMap<String, Option<u16>> {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../docs/registers/ERROR_CODES.md"
        );
        let text = std::fs::read_to_string(path).expect("读不到 ERROR_CODES.md");
        let mut map = BTreeMap::new();
        for line in text.lines() {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            // 表格行形如：| `E_XXX` | 403 | 含义 | 出处 |
            if cells.len() > 3 && cells[1].starts_with("`E_") {
                let code = cells[1].trim_matches('`').to_string();
                map.insert(code, cells[2].parse::<u16>().ok());
            }
        }
        map
    }

    #[test]
    fn 代码中的错误码与登记表完全一致() {
        let doc = registered();
        let code: BTreeMap<String, Option<u16>> = ErrorCode::ALL
            .iter()
            .map(|c| (c.as_str().to_string(), c.http_status()))
            .collect();
        assert_eq!(
            code, doc,
            "代码里的错误码与 ERROR_CODES.md 不一致，请两边同步"
        );
    }

    #[test]
    fn 错误码命名符合规范() {
        for c in ErrorCode::ALL {
            let s = c.as_str();
            assert!(
                s.starts_with("E_") && s == s.to_uppercase(),
                "{s} 命名不规范"
            );
        }
    }
}
