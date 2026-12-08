//! 三道门：Host 校验、Origin 校验、登录校验。
//!
//! - `host_guard`：全局中间件，非法 Host 一律 403 / E_HTTP_HOST，不信任任何转发头。
//! - `check_origin`：会带 cookie 的修改类请求必须带合法 Origin（防跨站伪造请求）。
//! - `require_login`：其他特性给“受保护接口”套上的中间件，没登录就 401 并留痕。

use super::{session, store};
use crate::app::AppState;
use crate::error::{ApiError, ErrorCode};
use axum::extract::{Request, State};
use axum::http::{header, HeaderMap, Method};
use axum::middleware::Next;
use axum::response::Response;
use std::sync::Arc;

/// 允许的主机名。只认这三个，别的（包括内网 IP、域名）一律拒绝。
const ALLOWED_HOSTS: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];

/// 判断 `host:port` 形式的 authority 是否合法：主机名在白名单内，端口必须出现且在允许列表里。
pub fn authority_allowed(authority: &str, allowed_ports: &[u16]) -> bool {
    // 带用户信息（a@b）等怪形式直接拒绝
    if authority.contains('@') || authority.contains('/') {
        return false;
    }
    let (host, port) = match authority.rfind(':') {
        // IPv6 形如 [::1]:8787；要确保冒号在方括号之后，而不是 [::1] 内部的冒号
        Some(i) if !authority[i..].contains(']') => (&authority[..i], &authority[i + 1..]),
        _ => return false, // 没写端口，无法与服务端端口匹配
    };
    let Ok(port) = port.parse::<u16>() else {
        return false;
    };
    ALLOWED_HOSTS.contains(&host.to_ascii_lowercase().as_str()) && allowed_ports.contains(&port)
}

/// 取请求的 authority：优先 Host 头；HTTP/2 没有 Host 头时用 URI 里的 authority。
fn request_authority(req: &Request) -> Option<String> {
    req.headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
        .or_else(|| req.uri().authority().map(|a| a.to_string()))
}

/// 全局中间件：Host 不合法就在任何处理之前返回 403。
/// 通过后把共享状态放进请求扩展，供 `require_login` 取用
/// （这样其他特性只需 `from_fn(require_login)`，不必自己传状态）。
pub async fn host_guard(
    State(state): State<Arc<AppState>>,
    mut req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    match request_authority(&req) {
        Some(a) if authority_allowed(&a, &state.allowed_ports) => {
            req.extensions_mut().insert(state);
            Ok(next.run(req).await)
        }
        _ => Err(ApiError::new(ErrorCode::HttpHost, "Host 不合法，已拒绝")),
    }
}

/// 校验 Origin：形如 `http://127.0.0.1:5173`，主机与端口都须在允许范围内。
pub fn check_origin(headers: &HeaderMap, state: &AppState) -> Result<(), ApiError> {
    let reject = || {
        store::audit(
            &state.core,
            session::now(),
            "origin_rejected",
            "Origin 缺失或不合法",
        );
        ApiError::new(ErrorCode::AuthOrigin, "Origin 缺失或不合法，已拒绝")
    };
    let origin = headers
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .ok_or_else(reject)?;
    match origin.strip_prefix("http://") {
        Some(authority) if authority_allowed(authority, &state.allowed_ports) => Ok(()),
        _ => Err(reject()),
    }
}

/// 判断请求是否带着有效会话。
pub fn is_logged_in(headers: &HeaderMap, state: &AppState) -> Result<bool, ApiError> {
    let token = headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(session::token_from_cookie_header);
    match token {
        Some(t) => store::session_valid(&state.core, &session::hash_token(&t), session::now()),
        None => Ok(false),
    }
}

/// 给受保护接口使用：`router.route_layer(from_fn(require_login))`。
/// 修改类请求（非 GET/HEAD/OPTIONS）还要通过 Origin 校验。
pub async fn require_login(req: Request, next: Next) -> Result<Response, ApiError> {
    // 状态由 host_guard 放入扩展；取不到说明装配有误，按内部错误处理（不放行）
    let state = req
        .extensions()
        .get::<Arc<AppState>>()
        .cloned()
        .ok_or_else(|| ApiError::internal("登录校验缺少共享状态"))?;
    if !is_logged_in(req.headers(), &state)? {
        store::audit(
            &state.core,
            session::now(),
            "denied",
            &format!(
                "未登录访问受保护接口：{} {}",
                req.method(),
                req.uri().path()
            ),
        );
        return Err(ApiError::new(ErrorCode::AuthRequired, "请先登录"));
    }
    if !matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS) {
        check_origin(req.headers(), &state)?;
    }
    Ok(next.run(req).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PORTS: [u16; 2] = [8787, 5173];

    #[test]
    fn 合法的_host_通过() {
        for a in [
            "localhost:8787",
            "127.0.0.1:8787",
            "[::1]:8787",
            "LOCALHOST:5173",
        ] {
            assert!(authority_allowed(a, &PORTS), "{a} 应通过");
        }
    }

    #[test]
    fn 非法的_host_被拒绝() {
        for a in [
            "evil.com:8787",
            "127.0.0.1:9999", // 端口不匹配
            "127.0.0.1",      // 没写端口
            "localhost.evil.com:8787",
            "127.0.0.1:8787@evil.com",
            "[::2]:8787",
            "10.0.0.5:8787",
            "",
        ] {
            assert!(!authority_allowed(a, &PORTS), "{a} 应被拒绝");
        }
    }
}
