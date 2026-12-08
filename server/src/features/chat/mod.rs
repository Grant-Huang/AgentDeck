//! 特性：悬浮会话（工单 15，风险 R2）。
//!
//! 接口（全部要求登录；修改类另须 Origin 校验，由 `require_login` 统一把关）：
//! - `GET  /api/chat/messages`          常驻会话的全部消息（没有会话则建空会话）
//! - `POST /api/chat/messages`          发一条消息，等完整回答后一次性返回（非流式）
//! - `POST /api/chat/messages/stream`   同上，以 SSE 流式返回（事件：`delta`/`done`/`error`）
//!
//! 铁律：发给模型的只有会话里的对话文字；密钥只出现在发往模型接口的请求头里
//! （见 `model.rs`）；回答内容全部来自模型接口，服务端不编造。
//! 模型失败时，用户发出的消息保留在库里（说过的话如实保存），错误按统一错误码返回。

pub mod model;
pub mod store;

use crate::app::AppState;
use crate::error::{ApiError, ErrorCode};
use crate::features::auth::guard;
use crate::features::auth::session;
use crate::features::chat::model::ModelConfig;
use crate::features::chat::store::ChatMessage;
use axum::body::Bytes;
use axum::extract::State;
use axum::middleware::from_fn;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use std::convert::Infallible;
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio_stream::wrappers::UnboundedReceiverStream;

/// 本特性的路由；由 `features::router` 追加一行挂载。
pub fn routes() -> Router<Arc<AppState>> {
    let protected = Router::new()
        .route("/api/chat/messages", get(list).post(send))
        .route("/api/chat/messages/stream", post(send_stream))
        .route_layer(from_fn(guard::require_login));
    Router::new().merge(protected)
}

/// 发送内容的上限（字符数）。超限拒绝，防止误把大段资料整块发给云端。
const MAX_CONTENT_CHARS: usize = 4000;

#[derive(Deserialize)]
struct SendBody {
    content: String,
}

/// 解析发送内容：非空、不超上限。
fn parse_content(body: &Bytes) -> Result<String, ApiError> {
    let b: SendBody = serde_json::from_slice(body)
        .map_err(|_| ApiError::new(ErrorCode::BadRequest, "请求体应为 {\"content\": \"…\"}"))?;
    let n = b.content.chars().count();
    if n == 0 {
        return Err(ApiError::new(ErrorCode::BadRequest, "消息不能为空"));
    }
    if n > MAX_CONTENT_CHARS {
        return Err(ApiError::new(
            ErrorCode::BadRequest,
            format!("消息过长（上限 {MAX_CONTENT_CHARS} 字符）"),
        ));
    }
    Ok(b.content)
}

/// 界面上显示的统一错误：错误码 + 说明。密钥等敏感信息不会出现在这里。
fn error_value(e: &ApiError) -> Value {
    json!({"code": e.code.as_str(), "message": e.message})
}

/// 把一个 JSON 值包成 SSE 事件的数据部分。
fn data_event(v: &Value) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "{}".to_string())
}

/// 登录后取常驻会话与全部消息。
async fn list(State(state): State<Arc<AppState>>) -> Result<Json<Value>, ApiError> {
    let sid = store::ensure_session(&state.core, session::now())?;
    let messages = store::list_messages(&state.core, sid)?;
    Ok(Json(json!({"status": "success", "data": {"messages": messages}})))
}

/// 会话里已有的全部消息，作为发给模型的上下文（包含刚插入的用户消息）。
fn history(state: &AppState, sid: i64) -> Result<Vec<ChatMessage>, ApiError> {
    store::list_messages(&state.core, sid)
}

fn model_config(state: &AppState) -> Result<ModelConfig, ApiError> {
    state.model.clone().ok_or_else(|| {
        ApiError::new(
            ErrorCode::ModelNotConfigured,
            "模型接口未配置：需要环境变量 AGENTDECK_MODEL_BASE_URL、AGENTDECK_MODEL_API_KEY、AGENTDECK_MODEL_NAME",
        )
    })
}

/// 非流式发送：先存用户消息（说过的话如实保存，模型不可用也保留），
/// 再等模型完整回答，回答入库后一并返回。
async fn send(State(state): State<Arc<AppState>>, body: Bytes) -> Result<Json<Value>, ApiError> {
    let content = parse_content(&body)?;
    let now = session::now();
    let sid = store::ensure_session(&state.core, now)?;
    store::insert_message(&state.core, sid, "user", &content, now)?;
    let cfg = model_config(&state)?;
    let answer = cfg.complete(&history(&state, sid)?).await?;
    let reply = store::insert_message(&state.core, sid, "assistant", &answer, now)?;
    Ok(Json(json!({"status": "success", "data": {"message": reply}})))
}

/// 流式发送：先存用户消息；回答的每一段以 `delta` 事件转发；全部收完后回答入库，
/// 以 `done` 事件给出完整消息；中途失败以 `error` 事件给出统一错误码（不编造部分回答）。
/// 请求阶段就失败（未配置、参数不合法、未登录）仍按统一 JSON 错误返回，不进入流。
async fn send_stream(State(state): State<Arc<AppState>>, body: Bytes) -> Result<Response, ApiError> {
    let content = parse_content(&body)?;
    let now = session::now();
    let sid = store::ensure_session(&state.core, now)?;
    store::insert_message(&state.core, sid, "user", &content, now)?;
    let cfg = model_config(&state)?;
    let hist = history(&state, sid)?;

    let (tx, rx) = mpsc::unbounded_channel::<Result<Event, Infallible>>();
    let st = state.clone();
    tokio::spawn(async move {
        let mut full = String::new();
        let result = cfg
            .complete_stream(&hist, |delta| {
                full.push_str(delta);
                let _ = tx.send(Ok(
                    Event::default().event("delta").data(data_event(&json!({"text": delta})))
                ));
            })
            .await;
        match result {
            Ok(()) => {
                let saved = store::insert_message(&st.core, sid, "assistant", &full, session::now());
                match saved {
                    Ok(msg) => {
                        let _ = tx.send(Ok(
                            Event::default()
                                .event("done")
                                .data(data_event(&json!({"message": msg})))
                        ));
                    }
                    Err(e) => {
                        let _ = tx.send(Ok(
                            Event::default().event("error").data(data_event(&error_value(&e)))
                        ));
                    }
                }
            }
            Err(e) => {
                let _ = tx.send(Ok(
                    Event::default().event("error").data(data_event(&error_value(&e)))
                ));
            }
        }
    });

    Ok(Sse::new(UnboundedReceiverStream::new(rx))
        .keep_alive(KeepAlive::default())
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 内容校验_空与超限拒绝() {
        let ok = parse_content(&Bytes::from(r#"{"content":"你好"}"#)).unwrap();
        assert_eq!(ok, "你好");
        let empty = parse_content(&Bytes::from(r#"{"content":""#)).unwrap_err();
        assert_eq!(empty.code, ErrorCode::BadRequest);
        let long = format!("{{\"content\":\"{}\"}}", "字".repeat(MAX_CONTENT_CHARS + 1));
        let too_long = parse_content(&Bytes::from(long)).unwrap_err();
        assert_eq!(too_long.code, ErrorCode::BadRequest);
        let bad = parse_content(&Bytes::from("不是json")).unwrap_err();
        assert_eq!(bad.code, ErrorCode::BadRequest);
    }

    #[test]
    fn 错误值只含码与说明() {
        let e = ApiError::new(ErrorCode::ModelUpstream, "模型接口返回状态码 500");
        let v = error_value(&e);
        assert_eq!(v["code"], "E_MODEL_UPSTREAM");
        assert_eq!(v["message"], "模型接口返回状态码 500");
    }
}
