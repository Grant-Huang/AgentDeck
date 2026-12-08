//! 接口测试：不开端口，直接把请求交给路由（比真连网更快更稳）。

use agentdeck_server::app::{build_router, AppState};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use std::sync::Arc;
use tower::ServiceExt;

async fn get(path: &str) -> (StatusCode, Value) {
    let dir = tempfile::tempdir().unwrap();
    let app = build_router(Arc::new(AppState::open(dir.path()).unwrap()));
    let resp = app
        .oneshot(
            Request::get(path)
                .header("host", "127.0.0.1:8787")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
async fn 健康检查返回服务端版本与两个库的版本() {
    let (status, body) = get("/api/health").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "success");
    assert_eq!(body["data"]["server_version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(body["data"]["core_db"]["kind"], "core");
    assert!(body["data"]["core_db"]["version"].as_i64().unwrap() >= 1);
    assert_eq!(body["data"]["mode_db"]["kind"], "mode");
    assert!(body["data"]["mode_db"]["version"].as_i64().unwrap() >= 1);
}

#[tokio::test]
async fn 未知接口返回统一错误格式() {
    let (status, body) = get("/api/nope").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["status"], "error");
    assert_eq!(body["code"], "E_NOT_FOUND");
    assert!(body["message"].as_str().unwrap().len() > 0);
}
