//! 设备矩阵的接口测试（工单 04）。
//! 不开端口：请求直接交给路由。世界来源用 03 的测试替身 `world_fake_mom.py` 顶替。
//! 覆盖工单验收项：24 台设备按机型分组、8 种状态、Mock 明确标出、
//! 来源不可用时与 03 一致（同一错误码）、需登录、只读。

use agentdeck_server::app::{build_router, AppState};
use agentdeck_server::features::world::launch::{start, WorldConfig};
use agentdeck_server::features::world::WorldState;
use axum::body::Body;
use axum::http::{header, HeaderMap, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use tower::ServiceExt;

const HOST: &str = "127.0.0.1:8787";
const ORIGIN: &str = "http://127.0.0.1:5173";
const PASS: &str = "correct-horse-battery";

/// 8 种设备状态的标识（与 MOM-MCP #252 会签一致）。
const STATES: [&str; 8] = [
    "running",
    "idle",
    "starved",
    "blocked",
    "fault",
    "repair",
    "changeover",
    "planned_stop",
];

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    raw: String,
    json: Value,
}

struct Server {
    app: Router,
}

impl Server {
    fn new(world: WorldState) -> Server {
        let dir = tempfile::tempdir().unwrap();
        let mut state = AppState::open(dir.path()).unwrap();
        state.world = world;
        // 目录需活到测试结束：交给系统在进程结束时清理
        let _ = dir.keep();
        Server {
            app: build_router(Arc::new(state)),
        }
    }

    async fn call(&self, method: &str, path: &str, extra: &[(&str, &str)]) -> Reply {
        let mut b = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, HOST);
        for (k, v) in extra {
            b = b.header(*k, *v);
        }
        let req = if method == "POST" {
            b.header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({"passphrase": PASS}).to_string()))
        } else {
            b.body(Body::empty())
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

    async fn cookie(&self) -> String {
        let r = self
            .call("POST", "/api/auth/setup", &[("origin", ORIGIN)])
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
}

/// 用 03 的替身接入一个“可用”的世界。
async fn connected_world() -> WorldState {
    let tmp = tempfile::tempdir().unwrap().keep();
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/world_fake_mom.py");
    let bin = tmp.join("fake.sh");
    std::fs::write(&bin, format!("#!/bin/sh\nexec python3 '{script}' \"$@\"\n")).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let cfg = WorldConfig {
        mom_bin: PathBuf::from(bin),
        site: "SITE-A".into(),
        seed: 1,
        expected_fingerprint: None,
        sim_speed: None,
    };
    start(&cfg, &tmp.join("mom")).await.unwrap()
}

#[tokio::test]
async fn 未登录不能看设备矩阵() {
    let s = Server::new(WorldState::disabled());
    let r = s.call("GET", "/api/devices", &[]).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(r.json["code"], "E_AUTH_REQUIRED");
}

#[tokio::test]
async fn 来源不可用时与世界时钟用同一个错误码() {
    let s = Server::new(WorldState::disabled());
    let c = s.cookie().await;
    let r = s.call("GET", "/api/devices", &[("cookie", &c)]).await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(r.json["code"], "E_WORLD_UNAVAILABLE");
    // 与 03 的世界时钟表现一致
    let clock = s.call("GET", "/api/world/clock", &[("cookie", &c)]).await;
    assert_eq!(clock.json["code"], r.json["code"]);
}

#[tokio::test]
async fn 二十四台设备按机型分四组() {
    let s = Server::new(connected_world().await);
    let c = s.cookie().await;
    let r = s.call("GET", "/api/devices", &[("cookie", &c)]).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.raw);
    let groups = r.json["data"]["groups"].as_array().unwrap();
    let shape: Vec<(String, usize)> = groups
        .iter()
        .map(|g| {
            (
                g["label"].as_str().unwrap().to_string(),
                g["devices"].as_array().unwrap().len(),
            )
        })
        .collect();
    assert_eq!(
        shape,
        vec![
            ("立式加工中心".to_string(), 10),
            ("卧式加工中心".to_string(), 6),
            ("车削中心".to_string(), 6),
            ("五轴加工中心".to_string(), 2),
        ]
    );
    // 合计 24 台，编号不重复
    let mut ids: Vec<&str> = groups
        .iter()
        .flat_map(|g| g["devices"].as_array().unwrap())
        .map(|d| d["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids.len(), 24);
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 24, "编号不得重复");
}

#[tokio::test]
async fn 状态只用八种标识且图例列全八种() {
    let s = Server::new(connected_world().await);
    let c = s.cookie().await;
    let r = s.call("GET", "/api/devices", &[("cookie", &c)]).await;
    let legend: Vec<&str> = r.json["data"]["states"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["id"].as_str().unwrap())
        .collect();
    assert_eq!(legend, STATES, "图例须按固定顺序列全 8 种");
    for g in r.json["data"]["groups"].as_array().unwrap() {
        for d in g["devices"].as_array().unwrap() {
            let st = d["state"].as_str().unwrap();
            assert!(STATES.contains(&st), "未知状态 {st}");
        }
    }
}

#[tokio::test]
async fn 设备清单与状态都明确标为_mock() {
    let s = Server::new(connected_world().await);
    let c = s.cookie().await;
    let r = s.call("GET", "/api/devices", &[("cookie", &c)]).await;
    assert_eq!(r.json["data"]["source"]["roster"], "mock");
    assert_eq!(r.json["data"]["source"]["states"], "mock");
    // 回包里带着每项 Mock 对应的 MOM-MCP 需求编号，页面据此标注
    let mocks = r.json["data"]["mocks"].as_array().unwrap();
    assert!(!mocks.is_empty());
    for m in mocks {
        assert!(m["mom_mcp"].as_str().unwrap().starts_with('R'));
    }
}

#[tokio::test]
async fn 设备矩阵没有写方法() {
    let s = Server::new(WorldState::disabled());
    let c = s.cookie().await;
    for method in ["PUT", "PATCH", "DELETE"] {
        let r = s
            .call(
                method,
                "/api/devices",
                &[("cookie", &c), ("origin", ORIGIN)],
            )
            .await;
        assert_eq!(r.status, StatusCode::METHOD_NOT_ALLOWED, "{method}");
    }
}
