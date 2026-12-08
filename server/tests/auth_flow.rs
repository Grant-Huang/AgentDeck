//! 口令登录的接口测试（工单 02，验收用例 M1-AC04 的“人凭证”部分）。
//! 不开端口：直接把请求交给路由。每个测试用独立的临时数据目录。

use agentdeck_server::app::{build_router, AppState};
use axum::body::Body;
use axum::http::{header, HeaderMap, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::sync::Arc;
use tower::ServiceExt;

const HOST: &str = "127.0.0.1:8787";
const ORIGIN: &str = "http://127.0.0.1:8787";
const PASS: &str = "correct-horse-battery";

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
    fn new() -> Server {
        let dir = tempfile::tempdir().unwrap();
        let state = Arc::new(AppState::open(dir.path()).unwrap());
        let app = build_router(state.clone());
        Server { dir, state, app }
    }

    /// 发请求。`extra` 是额外的请求头；默认带合法 Host。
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

    /// 带合法 Origin 的 POST（浏览器同源请求的样子）。
    async fn post(&self, path: &str, cookie: Option<&str>, body: Value) -> Reply {
        let mut extra = vec![("origin", ORIGIN)];
        if let Some(c) = cookie {
            extra.push(("cookie", c));
        }
        self.call("POST", path, &extra, Some(body)).await
    }

    /// 设置口令并返回会话 cookie（形如 `agentdeck_session=…`）。
    async fn setup_and_cookie(&self) -> String {
        let r = self
            .post("/api/auth/setup", None, json!({"passphrase": PASS}))
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.raw);
        cookie_pair(&r)
    }

    /// 核心库里留痕事件的名字列表。
    fn audit_events(&self) -> Vec<String> {
        self.state
            .core
            .read(|c| {
                let mut st = c.prepare("SELECT event FROM auth_audit ORDER BY id")?;
                let rows = st.query_map([], |r| r.get::<_, String>(0))?;
                rows.collect()
            })
            .unwrap()
    }
}

/// 从 Set-Cookie 里取出 `名=值` 部分。
fn cookie_pair(r: &Reply) -> String {
    let sc = r
        .headers
        .get(header::SET_COOKIE)
        .expect("应下发 Set-Cookie")
        .to_str()
        .unwrap();
    sc.split(';').next().unwrap().to_string()
}

#[tokio::test]
async fn 首次设置口令后即登录_且只能设置一次() {
    let s = Server::new();
    let before = s.call("GET", "/api/auth/status", &[], None).await;
    assert_eq!(
        before.json["data"],
        json!({"configured": false, "authenticated": false})
    );

    let cookie = s.setup_and_cookie().await;
    let after = s
        .call("GET", "/api/auth/status", &[("cookie", &cookie)], None)
        .await;
    assert_eq!(
        after.json["data"],
        json!({"configured": true, "authenticated": true})
    );

    let again = s
        .post(
            "/api/auth/setup",
            Some(&cookie),
            json!({"passphrase": "another-passphrase"}),
        )
        .await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    assert_eq!(again.json["code"], "E_AUTH_ALREADY_SET");
    // 旧口令仍然有效，没被覆盖
    let login = s
        .post("/api/auth/login", None, json!({"passphrase": PASS}))
        .await;
    assert_eq!(login.status, StatusCode::OK);
}

#[tokio::test]
async fn 太短的口令不能设置() {
    let s = Server::new();
    let r = s
        .post("/api/auth/setup", None, json!({"passphrase": "short"}))
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.json["code"], "E_BAD_REQUEST");
}

#[tokio::test]
async fn 未设置口令时登录被拒() {
    let s = Server::new();
    let r = s
        .post("/api/auth/login", None, json!({"passphrase": PASS}))
        .await;
    assert_eq!(r.json["code"], "E_AUTH_NOT_SET");
}

#[tokio::test]
async fn 正确口令登录_错误口令被拒() {
    let s = Server::new();
    s.setup_and_cookie().await;

    let bad = s
        .post(
            "/api/auth/login",
            None,
            json!({"passphrase": "wrong-passphrase"}),
        )
        .await;
    assert_eq!(bad.status, StatusCode::UNAUTHORIZED);
    assert_eq!(bad.json["code"], "E_AUTH_BAD_PASSPHRASE");
    assert!(
        bad.headers.get(header::SET_COOKIE).is_none(),
        "失败时不得下发 cookie"
    );

    let ok = s
        .post("/api/auth/login", None, json!({"passphrase": PASS}))
        .await;
    assert_eq!(ok.status, StatusCode::OK);
    let cookie = cookie_pair(&ok);
    let me = s
        .call("GET", "/api/auth/me", &[("cookie", &cookie)], None)
        .await;
    assert_eq!(me.status, StatusCode::OK);
}

#[tokio::test]
async fn 登录凭证是_httponly_samesite_strict_的_cookie() {
    let s = Server::new();
    let r = s
        .post("/api/auth/setup", None, json!({"passphrase": PASS}))
        .await;
    let sc = r.headers.get(header::SET_COOKIE).unwrap().to_str().unwrap();
    assert!(sc.contains("HttpOnly"), "{sc}");
    assert!(sc.contains("SameSite=Strict"), "{sc}");
}

#[tokio::test]
async fn 未登录访问受保护接口被拒并留痕() {
    let s = Server::new();
    let r = s.call("GET", "/api/auth/me", &[], None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(r.json["code"], "E_AUTH_REQUIRED");
    // 伪造的 cookie 同样被拒
    let fake = s
        .call(
            "GET",
            "/api/auth/me",
            &[("cookie", "agentdeck_session=deadbeef")],
            None,
        )
        .await;
    assert_eq!(fake.status, StatusCode::UNAUTHORIZED);
    let denied = s.audit_events().iter().filter(|e| *e == "denied").count();
    assert_eq!(denied, 2, "两次被拒都应留痕");
}

#[tokio::test]
async fn 登录失败也留痕() {
    let s = Server::new();
    s.setup_and_cookie().await;
    s.post(
        "/api/auth/login",
        None,
        json!({"passphrase": "wrong-passphrase"}),
    )
    .await;
    assert!(s.audit_events().contains(&"login_failed".to_string()));
}

#[tokio::test]
async fn 退出登录后令牌失效() {
    let s = Server::new();
    let cookie = s.setup_and_cookie().await;
    let out = s.post("/api/auth/logout", Some(&cookie), json!({})).await;
    assert_eq!(out.status, StatusCode::OK);
    let me = s
        .call("GET", "/api/auth/me", &[("cookie", &cookie)], None)
        .await;
    assert_eq!(
        me.status,
        StatusCode::UNAUTHORIZED,
        "退出后旧 cookie 不得再有效"
    );
}

#[tokio::test]
async fn 修改类请求必须带合法_origin() {
    let s = Server::new();
    // 没有 Origin
    let none = s
        .call(
            "POST",
            "/api/auth/setup",
            &[],
            Some(json!({"passphrase": PASS})),
        )
        .await;
    assert_eq!(none.status, StatusCode::FORBIDDEN);
    assert_eq!(none.json["code"], "E_AUTH_ORIGIN");
    // 外站 Origin
    for origin in [
        "http://evil.com",
        "http://127.0.0.1:9999",
        "https://127.0.0.1:8787",
        "null",
    ] {
        let r = s
            .call(
                "POST",
                "/api/auth/setup",
                &[("origin", origin)],
                Some(json!({"passphrase": PASS})),
            )
            .await;
        assert_eq!(r.json["code"], "E_AUTH_ORIGIN", "{origin} 应被拒绝");
    }
    // 开发时前端页面的 Origin（5173）允许
    let dev = s
        .call(
            "POST",
            "/api/auth/setup",
            &[("origin", "http://localhost:5173")],
            Some(json!({"passphrase": PASS})),
        )
        .await;
    assert_eq!(dev.status, StatusCode::OK);
}

#[tokio::test]
async fn 非法_host_返回_403_且不信任转发头() {
    let s = Server::new();
    for host in [
        "evil.com:8787",
        "127.0.0.1:9999",
        "127.0.0.1",
        "10.0.0.5:8787",
    ] {
        let r = s.call("GET", "/api/health", &[("host", host)], None).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{host}");
        assert_eq!(r.json["code"], "E_HTTP_HOST", "{host}");
    }
    // 转发头写成合法值也没用：只看 Host
    let r = s
        .call(
            "GET",
            "/api/health",
            &[
                ("host", "evil.com:8787"),
                ("x-forwarded-host", "127.0.0.1:8787"),
                ("forwarded", "host=127.0.0.1:8787"),
            ],
            None,
        )
        .await;
    assert_eq!(r.json["code"], "E_HTTP_HOST");
    // 合法三种写法通过
    for host in ["localhost:8787", "127.0.0.1:8787", "[::1]:8787"] {
        assert_eq!(
            s.call("GET", "/api/health", &[("host", host)], None)
                .await
                .status,
            StatusCode::OK,
            "{host}"
        );
    }
}

#[tokio::test]
async fn 缺少_host_也被拒绝() {
    let s = Server::new();
    let req = Request::get("/api/health").body(Body::empty()).unwrap();
    let resp = s.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
}

/// 把核心库目录下所有文件（主文件与 WAL）读成字节，用来扫描明文。
fn db_files_bytes(s: &Server) -> Vec<u8> {
    let mut all = Vec::new();
    for e in std::fs::read_dir(s.dir.path()).unwrap() {
        let p = e.unwrap().path();
        if p.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("core.db")
        {
            all.extend(std::fs::read(p).unwrap());
        }
    }
    all
}

fn contains(hay: &[u8], needle: &str) -> bool {
    hay.windows(needle.len()).any(|w| w == needle.as_bytes())
}

#[tokio::test]
async fn 口令与令牌不出现在响应_留痕_数据库文件里() {
    let s = Server::new();
    let setup = s
        .post("/api/auth/setup", None, json!({"passphrase": PASS}))
        .await;
    let cookie = cookie_pair(&setup);
    let token = cookie.split_once('=').unwrap().1.to_string();
    // 走几条路径：失败登录、成功登录、受保护接口、被拒
    let mut bodies = vec![setup.raw.clone()];
    for r in [
        s.post("/api/auth/login", None, json!({"passphrase": PASS}))
            .await,
        s.post(
            "/api/auth/login",
            None,
            json!({"passphrase": "wrong-passphrase"}),
        )
        .await,
        s.call("GET", "/api/auth/me", &[("cookie", &cookie)], None)
            .await,
        s.call("GET", "/api/auth/status", &[("cookie", &cookie)], None)
            .await,
        s.call("GET", "/api/auth/me", &[], None).await,
    ] {
        bodies.push(r.raw.clone());
        // 令牌只许出现在 Set-Cookie 头里，口令任何响应头里都不许有
        for (_, v) in r.headers.iter() {
            assert!(!v.to_str().unwrap_or("").contains(PASS));
        }
    }
    for b in &bodies {
        assert!(
            !b.contains(PASS) && !b.contains("wrong-passphrase"),
            "响应体含口令：{b}"
        );
        assert!(!b.contains(&token), "响应体含令牌：{b}");
    }
    // 留痕表里所有文字
    let audit_text: String = s
        .state
        .core
        .read(|c| {
            let mut st = c.prepare("SELECT event || ' ' || detail FROM auth_audit")?;
            let rows = st.query_map([], |r| r.get::<_, String>(0))?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?.join("\n"))
        })
        .unwrap();
    assert!(
        !audit_text.contains(PASS)
            && !audit_text.contains(&token)
            && !audit_text.contains("wrong-passphrase")
    );
    // 数据库文件：既没有口令明文，也没有令牌明文（只存哈希）
    let bytes = db_files_bytes(&s);
    assert!(!contains(&bytes, PASS), "数据库文件含口令明文");
    assert!(!contains(&bytes, "wrong-passphrase"));
    assert!(!contains(&bytes, &token), "数据库文件含令牌明文");
}
