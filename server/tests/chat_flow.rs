//! 悬浮会话的接口测试（工单 15）。
//! 不开端口：请求直接交给路由；模型接口用测试进程内起的一个 stub（假上游）顶替。
//! 覆盖工单验收项：登录门槛、未配置时统一错误码、流式与非流式、上游错误如实显示、
//! 会话与消息保存（刷新后仍在）、密钥不进响应与数据库文件。

use agentdeck_server::app::{build_router, AppState};
use agentdeck_server::features::chat::model::ModelConfig;
use axum::body::Body;
use axum::http::{header, HeaderMap, Request, StatusCode};
use axum::response::IntoResponse;
use axum::Router;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const HOST: &str = "127.0.0.1:8787";
const ORIGIN: &str = "http://127.0.0.1:5173";
const PASS: &str = "correct-horse-battery";
const KEY: &str = "TEST-SECRET-KEY-do-not-leak";
const ANSWER: &str = "你好，这是模型回答。";

/// 测试用的“一台服务端”：临时目录 + 状态 + 路由。
struct Server {
    dir: tempfile::TempDir,
    state: Arc<AppState>,
    app: Router,
}

/// 一次响应：状态码、响应头、响应体（原文与 JSON）。
struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    raw: String,
    json: Value,
}

impl Server {
    /// 新服务端。`model`：Some 为已配置（测试里指向 stub），None 为未配置。
    fn new(model: Option<ModelConfig>) -> Server {
        let dir = tempfile::tempdir().unwrap();
        let mut st = AppState::open(dir.path()).unwrap();
        st.model = model; // 显式覆盖，避免环境变量影响测试结果
        let state = Arc::new(st);
        let app = build_router(state.clone());
        Server { dir, state, app }
    }

    async fn call(
        &self,
        method: &str,
        path: &str,
        extra: &[(&str, &str)],
        body: Option<Value>,
    ) -> Reply {
        let mut b = Request::builder().method(method).uri(path);
        if !extra.iter().any(|(k, _)| k.eq_ignore_ascii_case("host")) {
            b = b.header(header::HOST, HOST);
        }
        for (k, v) in extra {
            b = b.header(*k, *v);
        }
        let req = match body {
            Some(v) => b
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(v.to_string())),
            None => b.body(Body::empty()),
        }
        .unwrap();
        let resp = self.app.clone().oneshot(req).await.unwrap();
        let (status, headers) = (resp.status(), resp.headers().clone());
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let raw = String::from_utf8_lossy(&bytes).to_string();
        let json = serde_json::from_str(&raw).unwrap_or(Value::Null);
        Reply {
            status,
            headers,
            raw,
            json,
        }
    }

    /// 带合法 Origin 与登录 cookie 的 POST。
    async fn post(&self, path: &str, cookie: &str, body: Value) -> Reply {
        self.call(
            "POST",
            path,
            &[("origin", ORIGIN), ("cookie", cookie)],
            Some(body),
        )
        .await
    }

    /// 设置口令并返回会话 cookie。
    async fn setup_and_cookie(&self) -> String {
        let r = self
            .call(
                "POST",
                "/api/auth/setup",
                &[("origin", ORIGIN)],
                Some(json!({"passphrase": PASS})),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.raw);
        r.headers
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_string()
    }

    /// 消息表里的 (role, content) 列表。
    fn rows(&self) -> Vec<(String, String)> {
        self.state
            .core
            .read(|c| {
                let mut st = c
                    .prepare("SELECT role, content FROM chat_message ORDER BY id")?;
                let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
                Ok(rows.collect::<Result<Vec<_>, _>>()?)
            })
            .unwrap()
    }
}

/// stub 上游收到的一次请求。
#[derive(Clone)]
struct Seen {
    auth: String,
    body: Value,
}

/// 起一个假的模型接口。`fail` 为 true 时一律返回 500。
async fn stub_model(fail: bool) -> (String, Arc<Mutex<Vec<Seen>>>) {
    let seen: Arc<Mutex<Vec<Seen>>> = Arc::new(Mutex::new(Vec::new()));
    let recorder = seen.clone();
    let app = Router::new().route(
        "/v1/chat/completions",
        axum::routing::post(
            move |headers: axum::http::HeaderMap, body: String| {
                let recorder = recorder.clone();
                async move {
                    if fail {
                        return (
                            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                            "upstream boom",
                        )
                            .into_response();
                    }
                    let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                    let stream = v["stream"].as_bool().unwrap_or(false);
                    recorder.lock().unwrap().push(Seen {
                        auth: headers
                            .get(header::AUTHORIZATION)
                            .and_then(|x| x.to_str().ok())
                            .unwrap_or("")
                            .to_string(),
                        body: v,
                    });
                    if stream {
                        let sse = format!(
                            "data: {}\n\ndata: {}\n\ndata: [DONE]\n\n",
                            json!({"choices":[{"delta":{"content":"你好，"}}]}),
                            json!({"choices":[{"delta":{"content":"这是模型回答。"}}]}),
                        );
                        axum::http::Response::builder()
                            .status(200)
                            .header(header::CONTENT_TYPE, "text/event-stream")
                            .body(Body::from(sse))
                            .unwrap()
                            .into_response()
                    } else {
                        axum::Json(json!({
                            "choices":[{"message":{"role":"assistant","content":ANSWER}}]
                        }))
                        .into_response()
                    }
                }
            },
        ),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (format!("http://{addr}/v1"), seen)
}

fn configured(base_url: &str) -> ModelConfig {
    ModelConfig::new(base_url, KEY, "test-model")
}

/// 把 SSE 原文解析成 (event, data_json) 列表。
fn sse_frames(raw: &str) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    for frame in raw.split("\n\n") {
        if frame.trim().is_empty() {
            continue;
        }
        let mut event = String::new();
        let mut data = Value::Null;
        for line in frame.lines() {
            if let Some(e) = line.strip_prefix("event:") {
                event = e.trim().to_string();
            }
            if let Some(d) = line.strip_prefix("data:") {
                data = serde_json::from_str(d.trim()).unwrap_or(Value::Null);
            }
        }
        out.push((event, data));
    }
    out
}

fn contains(hay: &str, needle: &str) -> bool {
    hay.contains(needle)
}

#[tokio::test]
async fn 未登录访问聊天接口被拒() {
    let s = Server::new(None);
    let g = s.call("GET", "/api/chat/messages", &[], None).await;
    assert_eq!(g.status, StatusCode::UNAUTHORIZED);
    assert_eq!(g.json["code"], "E_AUTH_REQUIRED");
    let p = s
        .call(
            "POST",
            "/api/chat/messages",
            &[("origin", ORIGIN)],
            Some(json!({"content": "你好"})),
        )
        .await;
    assert_eq!(p.status, StatusCode::UNAUTHORIZED);
    assert_eq!(p.json["code"], "E_AUTH_REQUIRED");
}

#[tokio::test]
async fn 未配置模型时返回统一错误码_且用户消息保留() {
    let s = Server::new(None);
    let cookie = s.setup_and_cookie().await;

    // 刷新场景：还没有任何消息
    let g = s.call("GET", "/api/chat/messages", &[("cookie", &cookie)], None).await;
    assert_eq!(g.status, StatusCode::OK);
    assert_eq!(g.json["data"]["messages"], json!([]));

    // 发送：模型未配置
    let r = s
        .post("/api/chat/messages", &cookie, json!({"content": "在吗"}))
        .await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(r.json["code"], "E_MODEL_NOT_CONFIGURED");
    assert!(!contains(&r.raw, KEY));

    // 说过的话如实保留，刷新后仍在
    assert_eq!(s.rows(), vec![("user".into(), "在吗".into())]);
    let g2 = s.call("GET", "/api/chat/messages", &[("cookie", &cookie)], None).await;
    assert_eq!(g2.json["data"]["messages"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn 非流式发送_回答入库_密钥只出现在发往模型接口的头里() {
    let (base, seen) = stub_model(false).await;
    let s = Server::new(Some(configured(&base)));
    let cookie = s.setup_and_cookie().await;

    let r = s
        .post("/api/chat/messages", &cookie, json!({"content": "今天有什么安排"}))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.raw);
    assert_eq!(r.json["data"]["message"]["role"], "assistant");
    assert_eq!(r.json["data"]["message"]["content"], ANSWER);
    assert!(!contains(&r.raw, KEY), "响应体不得含密钥");

    // 刷新后仍在：用户消息 + 助手回答
    let g = s.call("GET", "/api/chat/messages", &[("cookie", &cookie)], None).await;
    let msgs = g.json["data"]["messages"].as_array().unwrap();
    assert_eq!(msgs.len(), 2);
    assert_eq!(msgs[0]["role"], "user");
    assert_eq!(msgs[1]["content"], ANSWER);

    // 发往模型接口的请求：密钥只在 Authorization 头；对话只有用户输入，不夹带别的
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].auth, format!("Bearer {KEY}"));
    assert_eq!(seen[0].body["model"], "test-model");
    let msgs = seen[0].body["messages"].as_array().unwrap();
    assert_eq!(msgs.len(), 1, "发给模型的只有这条用户消息");
    assert_eq!(msgs[0]["role"], "user");
    assert_eq!(msgs[0]["content"], "今天有什么安排");

    // 数据库文件里没有密钥
    let mut all = Vec::new();
    for e in std::fs::read_dir(s.dir.path()).unwrap() {
        all.extend(std::fs::read(e.unwrap().path()).unwrap());
    }
    assert!(
        !all.windows(KEY.len()).any(|w| w == KEY.as_bytes()),
        "数据库文件含密钥"
    );
}

#[tokio::test]
async fn 流式发送_delta之后done_回答完整入库() {
    let (base, _seen) = stub_model(false).await;
    let s = Server::new(Some(configured(&base)));
    let cookie = s.setup_and_cookie().await;

    let r = s
        .post(
            "/api/chat/messages/stream",
            &cookie,
            json!({"content": "讲个一句话的故事"}),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(
        r.headers
            .get(header::CONTENT_TYPE)
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("text/event-stream"),
        "流式响应应为 SSE"
    );
    let frames = sse_frames(&r.raw);
    let deltas: Vec<_> = frames.iter().filter(|(e, _)| e == "delta").collect();
    assert_eq!(deltas.len(), 2, "{:?}", frames);
    assert_eq!(deltas[0].1["text"], "你好，");
    let done = frames.iter().find(|(e, _)| e == "done").expect("应有 done 事件");
    assert_eq!(done.1["message"]["role"], "assistant");
    assert_eq!(done.1["message"]["content"], "你好，这是模型回答。");

    // 完整回答入库，刷新后仍在
    assert_eq!(
        s.rows(),
        vec![
            ("user".into(), "讲个一句话的故事".into()),
            ("assistant".into(), "你好，这是模型回答。".into()),
        ]
    );
    let g = s.call("GET", "/api/chat/messages", &[("cookie", &cookie)], None).await;
    assert_eq!(g.json["data"]["messages"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn 上游500时如实显示统一错误码_不回显上游内容与密钥() {
    // 非流式
    let (base, _) = stub_model(true).await;
    let s = Server::new(Some(configured(&base)));
    let cookie = s.setup_and_cookie().await;
    let r = s
        .post("/api/chat/messages", &cookie, json!({"content": "会失败吗"}))
        .await;
    assert_eq!(r.status, StatusCode::BAD_GATEWAY);
    assert_eq!(r.json["code"], "E_MODEL_UPSTREAM");
    assert!(!contains(&r.raw, KEY), "错误响应含密钥");
    assert!(!contains(&r.raw, "upstream boom"), "错误响应回显了上游内容");
    assert_eq!(s.rows().len(), 1, "只有用户消息，没有编造的回答");

    // 流式：先收到 error 事件，且没有 done
    let (base2, _) = stub_model(true).await;
    let s2 = Server::new(Some(configured(&base2)));
    let cookie2 = s2.setup_and_cookie().await;
    let r2 = s2
        .post(
            "/api/chat/messages/stream",
            &cookie2,
            json!({"content": "流式也会失败吗"}),
        )
        .await;
    assert_eq!(r2.status, StatusCode::OK, "流式请求本身已受理");
    let frames = sse_frames(&r2.raw);
    let err = frames.iter().find(|(e, _)| e == "error").expect("应有 error 事件");
    assert_eq!(err.1["code"], "E_MODEL_UPSTREAM");
    assert!(!err.1["message"].as_str().unwrap_or("").contains(KEY));
    assert!(frames.iter().all(|(e, _)| e != "done"), "失败时不得有 done");
    assert!(s2.rows().iter().all(|(role, _)| role == "user"));
}

#[tokio::test]
async fn 空消息与超长消息被拒() {
    let (base, _) = stub_model(false).await;
    let s = Server::new(Some(configured(&base)));
    let cookie = s.setup_and_cookie().await;
    let empty = s.post("/api/chat/messages", &cookie, json!({"content": ""})).await;
    assert_eq!(empty.status, StatusCode::BAD_REQUEST);
    assert_eq!(empty.json["code"], "E_BAD_REQUEST");
    let long = "字".repeat(4001);
    let over = s
        .post("/api/chat/messages", &cookie, json!({ "content": long }))
        .await;
    assert_eq!(over.status, StatusCode::BAD_REQUEST);
}
