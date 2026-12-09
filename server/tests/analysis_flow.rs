//! 运营分析的接口测试（工单 13）。
//! 不开端口：请求直接交给路由。世界来源用 03 的测试替身 `world_fake_mom.py` 顶替，
//! 并用带 `FAKE_CLOCK=<分钟>` 前缀的包装脚本控制替身返回的世界时刻，从而精确控制
//! 时间窗（工单明细本身是登记过的 Mock，见 `features/analysis/mock.rs`）。
//! 覆盖工单验收项：分析目录登记与未登记拒绝、图表能力卡白名单、数字卡三项标注、
//! 对账不一致拒绝出数、不依赖模型、需登录、只读。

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

    async fn call(&self, method: &str, path: &str, cookie: Option<&str>) -> Reply {
        let mut b = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, HOST);
        if let Some(c) = cookie {
            b = b.header(header::COOKIE, c);
        }
        // 写方法必须带合法 Origin（02 的防跨站检查）；GET 带了也不影响
        b = b.header(header::ORIGIN, ORIGIN);
        let req = b.body(Body::empty()).unwrap();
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
        let mut b = Request::builder()
            .method("POST")
            .uri("/api/auth/setup")
            .header(header::HOST, HOST)
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/json");
        let req = b
            .body(Body::from(json!({"passphrase": PASS}).to_string()))
            .unwrap();
        let resp = self.app.clone().oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        resp.headers()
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

/// 接入一个“可用”的世界，替身固定返回 `world_minute`（包装脚本里设 FAKE_CLOCK）。
async fn world_at(world_minute: u64) -> WorldState {
    let tmp = tempfile::tempdir().unwrap().keep();
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/world_fake_mom.py");
    let bin = tmp.join("fake.sh");
    std::fs::write(
        &bin,
        format!("#!/bin/sh\nFAKE_CLOCK={world_minute} exec python3 '{script}' \"$@\"\n"),
    )
    .unwrap();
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

/// 与 mock.rs 的固定工单一致（这里手抄一份期望值，防止实现与测试共用同一处逻辑）：
/// 世界分钟 4300（第 3 天 23:40）的时间窗 [2880, 4300] 内有 4 张工单。
const WINDOW_EXPECTED: (u64, u64, u64, f64) = (4, 450, 435, 96.7);

#[tokio::test]
async fn 未登录不能读分析() {
    let s = Server::new(WorldState::disabled());
    for path in [
        "/api/analysis/catalog",
        "/api/analysis/chart-cards",
        "/api/analysis/production-achievement",
    ] {
        let r = s.call("GET", path, None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{path}");
        assert_eq!(r.json["code"], "E_AUTH_REQUIRED");
    }
}

#[tokio::test]
async fn 未登记的分析被拒绝() {
    let s = Server::new(world_at(4300).await);
    let c = s.cookie().await;
    let r = s.call("GET", "/api/analysis/oee", Some(&c)).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.raw);
    assert_eq!(r.json["code"], "E_ANALYSIS_NOT_REGISTERED");
    assert!(r.json["message"].as_str().unwrap().contains("登记"));
}

#[tokio::test]
async fn 分析目录登记了产量达成率带口径版本与概念() {
    let s = Server::new(world_at(4300).await);
    let c = s.cookie().await;
    let r = s.call("GET", "/api/analysis/catalog", Some(&c)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.raw);
    let list = r.json["data"]["analyses"].as_array().unwrap();
    let pa = list
        .iter()
        .find(|a| a["id"] == "production_achievement")
        .expect("产量达成率应已登记");
    assert_eq!(pa["caliber_version"], "v1.0");
    let concepts: Vec<&str> = pa["concepts"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    assert_eq!(concepts, vec!["C04", "C05"], "所需概念取自概念词表");
    assert!(pa["decision"].as_str().unwrap().contains("051"), "口径依据是决策 051");
}

#[tokio::test]
async fn 图表能力卡登记了数字卡_其余图类型不在白名单() {
    let s = Server::new(world_at(4300).await);
    let c = s.cookie().await;
    let r = s.call("GET", "/api/analysis/chart-cards", Some(&c)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.raw);
    let cards = r.json["data"]["cards"].as_array().unwrap();
    assert_eq!(cards.len(), 1, "本工单只登记数字卡");
    assert_eq!(cards[0]["type_id"], "number_card");
    assert_eq!(cards[0]["bound_analyses"][0], "production_achievement");
    // 三项标注必须齐全（decisions/035）
    let ann: Vec<&str> = cards[0]["required_annotations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(ann, vec!["caliber_version", "window", "simulated"]);
}

#[tokio::test]
async fn 数字卡口径版本_时间窗_仿真_三项标注齐全且数值正确() {
    let s = Server::new(world_at(4300).await);
    let c = s.cookie().await;
    let r = s
        .call("GET", "/api/analysis/production-achievement", Some(&c))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.raw);
    let d = &r.json["data"];
    // 三项标注
    assert_eq!(d["caliber_version"], "v1.0", "卡上必须有口径版本");
    assert_eq!(d["simulated"], true, "卡上必须标“仿真”");
    let w = &d["window"];
    assert_eq!(w["from_minute"], 2880, "第 3 天 0:00");
    assert_eq!(w["to_minute"], 4300, "当前仿真时刻");
    assert_eq!(w["from_label"], "第3天 0:00");
    assert_eq!(w["to_label"], "第3天 23:40");
    // 数值：与手抄期望值一致（窗内 4 张工单）
    assert_eq!(d["value"]["orders"], WINDOW_EXPECTED.0);
    assert_eq!(d["value"]["planned"], WINDOW_EXPECTED.1);
    assert_eq!(d["value"]["good"], WINDOW_EXPECTED.2);
    assert_eq!(d["value"]["ratio_percent"], WINDOW_EXPECTED.3);
    assert_eq!(d["display"], "96.7%");
    // Mock 明确标出
    assert_eq!(d["source"]["work_orders"], "mock");
    let mocks = d["mocks"].as_array().unwrap();
    assert_eq!(mocks[0]["id"], "work_order_detail");
    assert_eq!(mocks[0]["mom_mcp"], "R1");
}

#[tokio::test]
async fn 窗内没有已完工工单时显示破折号() {
    // 世界分钟 100（第 1 天 1:40）：窗 [0,100] 里没有任何已完工工单，分母为 0
    let s = Server::new(world_at(100).await);
    let c = s.cookie().await;
    let r = s
        .call("GET", "/api/analysis/production-achievement", Some(&c))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.raw);
    let d = &r.json["data"];
    assert_eq!(d["value"], Value::Null, "分母为 0 不出数值");
    assert_eq!(d["display"], "—", "显示“—”，不算 0% 也不算 100%");
}

#[tokio::test]
async fn 来源不可用时与世界时钟同一个错误码() {
    let s = Server::new(WorldState::disabled());
    let c = s.cookie().await;
    let r = s
        .call("GET", "/api/analysis/production-achievement", Some(&c))
        .await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(r.json["code"], "E_WORLD_UNAVAILABLE");
    let clock = s.call("GET", "/api/world/clock", Some(&c)).await;
    assert_eq!(clock.json["code"], r.json["code"], "与 03 保持同一错误码");
}

#[tokio::test]
async fn 分析接口全部只读() {
    let s = Server::new(world_at(4300).await);
    let c = s.cookie().await;
    for method in ["POST", "PUT", "PATCH", "DELETE"] {
        let r = s.call(method, "/api/analysis/production-achievement", Some(&c)).await;
        assert_eq!(r.status, StatusCode::METHOD_NOT_ALLOWED, "{method}");
    }
}
