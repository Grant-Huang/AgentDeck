//! 特性：口令登录（工单 02，风险 R3）。
//!
//! 接口：
//! - `GET  /api/auth/status`  是否已设置口令、当前是否已登录（公开）
//! - `POST /api/auth/setup`   首次设置口令并登录（只允许一次）
//! - `POST /api/auth/login`   输入口令登录
//! - `POST /api/auth/logout`  退出登录
//! - `GET  /api/auth/me`      受保护接口的样板：没登录返回 401
//!
//! 铁律：口令只以 Argon2 哈希保存；cookie 里的令牌入库前取 SHA-256；
//! 口令与令牌不进日志、不进响应体（令牌只在 Set-Cookie 里出现一次）。

pub mod guard;
pub mod password;
pub mod session;
pub mod store;

use crate::app::AppState;
use crate::error::{ApiError, ErrorCode};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue};
use axum::middleware::from_fn;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

/// 本特性的路由；由 `features::router` 追加一行挂载。
pub fn routes() -> Router<Arc<AppState>> {
    // 受保护的样板接口：用 route_layer 套上登录校验
    let protected = Router::new()
        .route("/api/auth/me", get(me))
        .route_layer(from_fn(guard::require_login));
    Router::new()
        .route("/api/auth/status", get(status))
        .route("/api/auth/setup", post(setup))
        .route("/api/auth/login", post(login))
        .route("/api/auth/logout", post(logout))
        .merge(protected)
}

#[derive(Deserialize)]
struct PassphraseBody {
    passphrase: String,
}

/// 解析请求体里的口令；格式不对或长度不合规一律 E_BAD_REQUEST。
fn parse_passphrase(body: &Bytes, check_len: bool) -> Result<String, ApiError> {
    let b: PassphraseBody = serde_json::from_slice(body)
        .map_err(|_| ApiError::new(ErrorCode::BadRequest, "请求体应为 {\"passphrase\": \"…\"}"))?;
    let n = b.passphrase.chars().count();
    if check_len && !(password::MIN_LEN..=password::MAX_LEN).contains(&n) {
        return Err(ApiError::new(
            ErrorCode::BadRequest,
            format!(
                "口令长度须在 {} 到 {} 个字符之间",
                password::MIN_LEN,
                password::MAX_LEN
            ),
        ));
    }
    if n > password::MAX_LEN {
        return Err(ApiError::new(ErrorCode::BadRequest, "口令过长"));
    }
    Ok(b.passphrase)
}

/// 带 Set-Cookie 的成功响应。令牌只出现在这个头里。
fn with_cookie(cookie: String, body: Value) -> Response {
    let mut resp = Json(body).into_response();
    // cookie 值只含十六进制字符与固定属性，必然是合法头值
    resp.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&cookie).expect("cookie 头值合法"),
    );
    resp
}

async fn status(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(json!({
        "status": "success",
        "data": {
            "configured": store::stored_hash(&state.core)?.is_some(),
            "authenticated": guard::is_logged_in(&headers, &state)?,
        }
    })))
}

async fn setup(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    guard::check_origin(&headers, &state)?;
    let passphrase = parse_passphrase(&body, true)?;
    // 先快速判断，避免白白做一次耗时的哈希；真正的“只能一次”由数据库保证
    if store::stored_hash(&state.core)?.is_some() {
        return Err(ApiError::new(
            ErrorCode::AuthAlreadySet,
            "口令已设置，不能重复设置",
        ));
    }
    let hash = password::hash(&passphrase)?;
    let token = session::new_token()?;
    store::setup(
        &state.core,
        &hash,
        &session::hash_token(&token),
        session::now(),
        session::TTL_SECS,
    )?;
    Ok(with_cookie(
        session::set_cookie_value(&token),
        json!({"status": "success", "data": {"authenticated": true}}),
    ))
}

async fn login(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    guard::check_origin(&headers, &state)?;
    let passphrase = parse_passphrase(&body, false)?;
    let Some(stored) = store::stored_hash(&state.core)? else {
        return Err(ApiError::new(
            ErrorCode::AuthNotSet,
            "还没有设置口令，请先设置",
        ));
    };
    if !password::verify(&passphrase, &stored) {
        store::audit(&state.core, session::now(), "login_failed", "口令错误");
        return Err(ApiError::new(ErrorCode::AuthBadPassphrase, "口令错误"));
    }
    let token = session::new_token()?;
    store::create_session(
        &state.core,
        &session::hash_token(&token),
        session::now(),
        session::TTL_SECS,
    )?;
    Ok(with_cookie(
        session::set_cookie_value(&token),
        json!({"status": "success", "data": {"authenticated": true}}),
    ))
}

async fn logout(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    guard::check_origin(&headers, &state)?;
    if let Some(t) = headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(session::token_from_cookie_header)
    {
        store::delete_session(&state.core, &session::hash_token(&t), session::now())?;
    }
    Ok(with_cookie(
        session::clear_cookie_value(),
        json!({"status": "success", "data": {"authenticated": false}}),
    ))
}

async fn me() -> Json<Value> {
    Json(json!({"status": "success", "data": {"authenticated": true}}))
}
