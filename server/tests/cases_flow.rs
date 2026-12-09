//! 案例接口测试（工单 06）。
//! 不开端口：请求直接交给路由。引擎循环不启动（那是 `main` 里接了真实世界才做的事），
//! 事件直接经 `engine::process_events` 注入；“世界分钟”用度量缓存模拟（引擎每分钟
//! 都会更新它）。覆盖工单验收项：需登录、列表排序（级别优先、同级剩余时限升序）、
//! 记录发生时间、超时判定、同一事件只建一个案例、度量有输出。

use agentdeck_server::app::{build_router, AppState};
use agentdeck_server::features::cases::engine::{self, EventKind, WorldEvent};
use agentdeck_server::features::cases::store::METRICS;
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Instant;
use tower::ServiceExt;

const HOST: &str = "127.0.0.1:8787";
const ORIGIN: &str = "http://127.0.0.1:5173";
const PASS: &str = "correct-horse-battery";

struct Reply {
    status: StatusCode,
    raw: String,
    json: Value,
}

struct Server {
    app: Router,
    /// 共享状态：测试用它直接向模式库注入事件（引擎循环在测试里不启动）
    state: Arc<AppState>,
}

impl Server {
    fn new() -> Server {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::open(dir.path()).unwrap();
        // 目录需活到测试结束：交给系统在进程结束时清理
        let _ = dir.keep();
        let state = Arc::new(state);
        let app = build_router(state.clone());
        Server { app, state }
    }

    /// 模式库（案例都在这里，决策 032）。
    fn mode_db(&self) -> &agentdeck_server::db::Db {
        &self.state.mode
    }

    async fn call(&self, method: &str, path: &str, extra: &[(&str, &str)]) -> Reply {
        let mut b = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, HOST);
        for (k, v) in extra.iter() {
            b = b.header(*k, *v);
        }
        let req = b.body(Body::empty()).unwrap();
        let resp = self.app.clone().oneshot(req).await.unwrap();
        let status = resp.status();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let raw = String::from_utf8_lossy(&bytes).to_string();
        let json = serde_json::from_str(&raw).unwrap_or(Value::Null);
        Reply { status, raw, json }
    }
}

fn fault(minute: u64, device: &str) -> WorldEvent {
    WorldEvent {
        source: "fault_event",
        event_id: Some(format!("mock-fault-{minute}-{device}")),
        kind: EventKind::MachineFault,
        object: device.to_string(),
        occurred_minute: minute,
        detail: format!("{device} 故障停机"),
    }
}

/// 把“世界分钟”推进到指定值（模拟引擎读到的时钟），供超时/剩余时限断言用。
fn advance_world_to(minute: u64) {
    METRICS.record_tick(Instant::now(), minute);
}

#[tokio::test]
async fn 未登录不能看案例() {
    let s = Server::new();
    let r = s.call("GET", "/api/cases", &[]).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(r.json["code"], "E_AUTH_REQUIRED");
    let m = s.call("GET", "/api/cases/metrics", &[]).await;
    assert_eq!(m.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn 没有案例时列表为空() {
    let s = Server::new();
    let c = login(&s).await;
    let r = s.call("GET", "/api/cases", &[("cookie", &c)]).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.raw);
    assert_eq!(r.json["data"]["cases"].as_array().unwrap().len(), 0);
    // world_minute 字段存在（引擎没跑过时是 null；度量是进程级的，不硬断言具体值）
    assert!(r.json["data"].get("world_minute").is_some());
}

#[tokio::test]
async fn 案例按_级别_再按剩余时限排序并带发生时间() {
    let s = Server::new();
    let c = login(&s).await;
    // 两个 P1（发生 100 与 50，截止 220 与 170）注入顺序故意倒着；
    // 用很大的“现在”注入第三个（截止 ~千万级），保证它不会干扰超时断言
    engine::process_events(s.mode_db(), "wa-cnc", 100, &[fault(100, "VMC-01")]).unwrap();
    engine::process_events(s.mode_db(), "wa-cnc", 50, &[fault(50, "HMC-02")]).unwrap();
    engine::process_events(s.mode_db(), "wa-cnc", 9_999_000, &[fault(9_999_000, "TURN-01")])
        .unwrap();
    let r = s.call("GET", "/api/cases", &[("cookie", &c)]).await;
    let cases = r.json["data"]["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 3);
    // 同级（都是 P1）按剩余时限升序：HMC-02（截止 170）在 VMC-01（截止 220）前，
    // TURN-01 的截止在千万级，一定最后
    assert_eq!(cases[0]["object"], "HMC-02");
    assert_eq!(cases[1]["object"], "VMC-01");
    assert_eq!(cases[2]["object"], "TURN-01");
    // 记录了“发生”时间（世界分钟与换算出的第几天几点）
    assert_eq!(cases[0]["occurred"]["minute"], 50);
    assert_eq!(cases[0]["occurred"]["day"], 1);
    assert_eq!(cases[0]["occurred"]["hour"], 0);
    assert_eq!(cases[0]["occurred"]["minute_of_hour"], 50);
    // 案例标识与命中规则
    assert_eq!(cases[0]["level"], 1);
    assert_eq!(cases[0]["rule_id"], "A2-FAULT-P1");
    assert!(cases[0]["case_id"].as_str().unwrap().starts_with("C-"));
    // 剩余时限与超时标记跟响应里的世界分钟自洽（同一时刻的缓存值；
    // 度量是进程级的，并行测试会改动它，所以不硬断言具体分钟）
    let wm = r.json["data"]["world_minute"].as_i64().unwrap_or(0);
    assert_eq!(
        cases[0]["remaining_minutes"].as_i64().unwrap(),
        170 - wm,
        "剩余时限 = 决定截止 − 当前世界分钟"
    );
    assert_eq!(
        cases[0]["overdue"].as_bool().unwrap(),
        wm > 170,
        "超时 = 世界分钟已过决定截止"
    );
}

#[tokio::test]
async fn 超时案例标出_overdue_但状态仍是_open() {
    let s = Server::new();
    let c = login(&s).await;
    // 用很大的“现在”（世界分钟必然早已超过 deadline=121）稳定构造一个已超时的案例
    engine::process_events(s.mode_db(), "wa-cnc", 1, &[fault(1, "VMC-01")]).unwrap();
    engine::process_events(s.mode_db(), "wa-cnc", 9_999_000, &[fault(9_999_000, "TURN-01")])
        .unwrap();
    advance_world_to(9_999_500);
    let r = s.call("GET", "/api/cases", &[("cookie", &c)]).await;
    let cases = r.json["data"]["cases"].as_array().unwrap();
    // VMC-01（截止 121）一定排在 TURN-01（截止千万级）前面
    assert_eq!(cases[0]["object"], "VMC-01");
    assert_eq!(cases[0]["overdue"], true, "世界分钟已过决定截止：标红");
    assert!(cases[0]["remaining_minutes"].as_i64().unwrap() < 0);
    // 状态仍是 open：超时不自动决定（人的批准不可由 Agent 代替）
    assert_eq!(cases[0]["status"], "open");
}

#[tokio::test]
async fn 同一事件只建一个案例() {
    let s = Server::new();
    let c = login(&s).await;
    engine::process_events(s.mode_db(), "wa-cnc", 3, &[fault(3, "VMC-01")]).unwrap();
    // 同一事件再来一次（模拟引擎重启后重放同一分钟）
    engine::process_events(s.mode_db(), "wa-cnc", 4, &[fault(3, "VMC-01")]).unwrap();
    let r = s.call("GET", "/api/cases", &[("cookie", &c)]).await;
    let cases = r.json["data"]["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 1, "幂等键相同：不重复建案");
}

#[tokio::test]
async fn 度量接口输出处理耗时() {
    let s = Server::new();
    let c = login(&s).await;
    advance_world_to(42); // 模拟引擎处理过一分钟
    let r = s.call("GET", "/api/cases/metrics", &[("cookie", &c)]).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.raw);
    let d = &r.json["data"];
    assert_eq!(d["budget_ms"], 20, "预算来自 decisions/036 的起始值");
    assert!(d["ticks"].as_u64().unwrap() >= 1);
    assert!(d["avg_ms"].as_f64().unwrap() >= 0.0);
    assert!(d["max_ms"].as_f64().unwrap() >= 0.0);
    // 度量是进程级的：并行测试会更新 last_world_minute，所以只断言它是数值
    assert!(d["last_world_minute"].is_u64());
}

#[tokio::test]
async fn 世界分钟未知时剩余时限与超时为_null() {
    let s = Server::new();
    let c = login(&s).await;
    engine::process_events(s.mode_db(), "wa-cnc", 3, &[fault(3, "VMC-01")]).unwrap();
    // 不推进度量缓存：若此刻缓存恰好是 null（引擎还没处理过任何分钟），
    // 剩余时限与超时都必须是 null（页面显示“未知”、不标红）。
    // 度量是进程级的，并行测试可能已让它变成数值——那种情况跳过正例。
    let r = s.call("GET", "/api/cases", &[("cookie", &c)]).await;
    if r.json["data"]["world_minute"].is_null() {
        let case0 = &r.json["data"]["cases"].as_array().unwrap()[0];
        assert!(case0["remaining_minutes"].is_null());
        assert!(case0["overdue"].is_null());
    }
}

// —— 辅助 ——

/// 登录并返回 cookie。auth/setup 的 Set-Cookie 在响应头里，这里单独拿一次。
async fn login(s: &Server) -> String {
    let b = Request::builder()
        .method("POST")
        .uri("/api/auth/setup")
        .header(header::HOST, HOST)
        .header("origin", ORIGIN)
        .header(header::CONTENT_TYPE, "application/json");
    let req = b
        .body(Body::from(json!({"passphrase": PASS}).to_string()))
        .unwrap();
    let resp = s.app.clone().oneshot(req).await.unwrap();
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
