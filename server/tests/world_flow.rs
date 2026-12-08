//! 世界时钟的接口测试（工单 03）。
//! 不开端口：请求直接交给路由；MOM-MCP 用测试替身 `world_fake_mom.py` 顶替，
//! 这样能制造“指纹不一致、通道断开”等真实 MOM-MCP 不方便制造的情况。
//! 文件末尾的“真实_”开头的测试用真实 MOM-MCP（需要 AGENTDECK_MOM_BIN，默认忽略，
//! 用 `make test-world` 运行）。
//! 覆盖工单验收项：来源是只读通道、每次读取留痕、调速比例未知不填 1 倍、
//! 来源不可用的统一错误码、指纹比对（一致/不一致/缺失）、种子不外露、没有写接口。

use agentdeck_server::app::{build_router, AppState};
use agentdeck_server::features::world::launch::{start, WorldConfig};
use agentdeck_server::features::world::WorldState;
use axum::body::Body;
use axum::http::{header, HeaderMap, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tower::ServiceExt;

const HOST: &str = "127.0.0.1:8787";
const ORIGIN: &str = "http://127.0.0.1:5173";
const PASS: &str = "correct-horse-battery";
const SEED: u64 = 424242;
const FP: &str =
    "factory-v1:sha256:abababababababababababababababababababababababababababababababab";

/// 生成一个包装脚本：先设好替身的环境变量，再运行 `world_fake_mom.py`。
/// 用包装脚本而不是改进程环境变量，是为了让并行测试互不干扰。
fn fake_bin(dir: &Path, env: &[(&str, &str)]) -> PathBuf {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/world_fake_mom.py");
    let mut body = String::from("#!/bin/sh\n");
    for (k, v) in env {
        body.push_str(&format!("export {k}='{v}'\n"));
    }
    body.push_str(&format!("exec python3 '{script}' \"$@\"\n"));
    let path = dir.join(format!("fake-{}.sh", env.len()));
    std::fs::write(&path, body).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn config(bin: PathBuf, expected: Option<&str>, speed: Option<f64>) -> WorldConfig {
    WorldConfig {
        mom_bin: bin,
        site: "SITE-A".into(),
        seed: SEED,
        expected_fingerprint: expected.map(str::to_string),
        sim_speed: speed,
    }
}

/// 测试用的“一台服务端”。
struct Server {
    _dir: tempfile::TempDir,
    state: Arc<AppState>,
    app: Router,
}

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    raw: String,
    json: Value,
}

impl Server {
    fn new(world: WorldState) -> Server {
        let dir = tempfile::tempdir().unwrap();
        let mut state = AppState::open(dir.path()).unwrap();
        state.world = world;
        let state = Arc::new(state);
        let app = build_router(state.clone());
        Server {
            _dir: dir,
            state,
            app,
        }
    }

    async fn call(
        &self,
        method: &str,
        path: &str,
        extra: &[(&str, &str)],
        body: Option<Value>,
    ) -> Reply {
        let mut b = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, HOST);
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

    async fn cookie(&self) -> String {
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

    async fn get(&self, path: &str, cookie: &str) -> Reply {
        self.call("GET", path, &[("cookie", cookie)], None).await
    }

    /// 留痕表里的 (ok, world_minute, detail)。
    fn audit(&self) -> Vec<(i64, Option<i64>, String)> {
        self.state
            .core
            .read(|c| {
                let mut st =
                    c.prepare("SELECT ok, world_minute, detail FROM world_read_audit ORDER BY id")?;
                let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
                rows.collect::<Result<Vec<_>, _>>()
            })
            .unwrap()
    }
}

/// 用替身启动并接入一台服务端；返回服务端与替身命令行日志的路径。
async fn connected(
    env: &[(&str, &str)],
    expected: Option<&str>,
    speed: Option<f64>,
) -> (Server, PathBuf) {
    let tmp = tempfile::tempdir().unwrap().keep();
    let log = tmp.join("argv.log");
    let mut all: Vec<(&str, &str)> = env.to_vec();
    let log_s = log.to_str().unwrap().to_string();
    all.push(("FAKE_LOG", &log_s));
    let bin = fake_bin(&tmp, &all);
    let world = start(&config(bin, expected, speed), &tmp.join("mom"))
        .await
        .unwrap();
    (Server::new(world), log)
}

#[tokio::test]
async fn 未登录不能读世界时钟() {
    let s = Server::new(WorldState::disabled());
    let r = s.call("GET", "/api/world/clock", &[], None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(r.json["code"], "E_AUTH_REQUIRED");
}

#[tokio::test]
async fn 来源不可用时返回统一错误码且页面其余部分不受影响() {
    let s = Server::new(WorldState::disabled());
    let c = s.cookie().await;
    let r = s.get("/api/world/clock", &c).await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(r.json["status"], "error");
    assert_eq!(r.json["code"], "E_WORLD_UNAVAILABLE");
    // 其余接口照常
    assert_eq!(s.get("/api/health", &c).await.status, StatusCode::OK);
    // 失败的读取同样留痕
    assert_eq!(s.audit().len(), 1);
    assert_eq!(s.audit()[0].0, 0);
}

#[tokio::test]
async fn 读到的是只读通道的真实时钟并换算成第几天几点() {
    // 世界分钟 1440*2+75 = 第 3 天 01:15
    let (s, _) = connected(&[("FAKE_CLOCK", "2955")], Some(FP), Some(2.5)).await;
    let c = s.cookie().await;
    let r = s.get("/api/world/clock", &c).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.raw);
    let d = &r.json["data"];
    assert_eq!(d["simulated"], true);
    assert_eq!(
        d["clock"],
        json!({"minute": 2955, "day": 3, "hour": 1, "minute_of_hour": 15})
    );
    assert_eq!(d["scenario"], "wa-cnc");
    assert_eq!(d["speed_ratio"], 2.5);
    assert_eq!(d["alignment"], "aligned");
}

#[tokio::test]
async fn 调速比例取不到时是空值而不是一倍() {
    let (s, _) = connected(&[], Some(FP), None).await;
    let c = s.cookie().await;
    let r = s.get("/api/world/clock", &c).await;
    assert!(
        r.json["data"]["speed_ratio"].is_null(),
        "未配置调度比例，必须是 null：{}",
        r.raw
    );
}

#[tokio::test]
async fn 每次读取都留痕且不含种子运行编号与指纹() {
    let (s, _) = connected(&[("FAKE_CLOCK", "60")], Some(FP), None).await;
    let c = s.cookie().await;
    for _ in 0..3 {
        assert_eq!(s.get("/api/world/clock", &c).await.status, StatusCode::OK);
    }
    let rows = s.audit();
    assert_eq!(rows.len(), 3, "三次读取应留三条痕");
    for (ok, minute, detail) in rows {
        assert_eq!((ok, minute), (1, Some(60)));
        assert!(
            !detail.contains(&SEED.to_string())
                && !detail.contains("run-seed")
                && !detail.contains("factory-v1")
        );
    }
}

#[tokio::test]
async fn 同场景同种子读两次读数一致() {
    let (s, _) = connected(&[("FAKE_CLOCK", "300")], Some(FP), None).await;
    let c = s.cookie().await;
    let a = s.get("/api/world/clock", &c).await.json;
    let b = s.get("/api/world/clock", &c).await.json;
    assert_eq!(a, b);
}

#[tokio::test]
async fn 同种子启动两次首页读数一致() {
    let (s1, _) = connected(&[("FAKE_CLOCK", "300")], Some(FP), None).await;
    let (s2, _) = connected(&[("FAKE_CLOCK", "300")], Some(FP), None).await;
    let (c1, c2) = (s1.cookie().await, s2.cookie().await);
    assert_eq!(
        s1.get("/api/world/clock", &c1).await.json,
        s2.get("/api/world/clock", &c2).await.json
    );
}

#[tokio::test]
async fn 指纹不一致时停在发布之前并报告脱敏摘要() {
    let tmp = tempfile::tempdir().unwrap().keep();
    let log = tmp.join("argv.log");
    let log_s = log.to_str().unwrap().to_string();
    let bin = fake_bin(&tmp, &[("FAKE_LOG", &log_s)]);
    let wrong =
        "factory-v1:sha256:0000000000000000000000000000000000000000000000000000000000000000";
    let err = match start(&config(bin, Some(wrong), None), &tmp.join("mom")).await {
        Ok(_) => panic!("指纹不一致必须拒绝启动"),
        Err(e) => e,
    };
    assert_eq!(err.code.as_str(), "E_WORLD_FINGERPRINT");
    assert!(err.message.contains("期望") && err.message.contains("实际"));
    assert!(
        !err.message.contains(FP) && !err.message.contains(wrong),
        "只给脱敏摘要"
    );
    // 关键：没有启动过任何带 --world-read-only 的只读连接，即没有发布绑定
    let launched = std::fs::read_to_string(&log).unwrap();
    assert!(
        !launched.contains("--world-read-only"),
        "不一致时不得发布只读绑定：{launched}"
    );
}

#[tokio::test]
async fn 指纹缺失只记缺失不记已对齐() {
    let (s, _) = connected(&[("FAKE_FINGERPRINT", "none")], Some(FP), None).await;
    let c = s.cookie().await;
    let r = s.get("/api/world/clock", &c).await;
    assert_eq!(r.json["data"]["alignment"], "fingerprint_missing");
}

#[tokio::test]
async fn 没有期望值时记未核对而不是已对齐() {
    let (s, _) = connected(&[], None, None).await;
    let c = s.cookie().await;
    assert_eq!(
        s.get("/api/world/clock", &c).await.json["data"]["alignment"],
        "not_checked"
    );
}

#[tokio::test]
async fn 种子只经受信通道只读连接只带绑定的运行() {
    let (s, log) = connected(&[], Some(FP), None).await;
    let c = s.cookie().await;
    let r = s.get("/api/world/clock", &c).await;
    // 回包里没有种子、运行编号、指纹
    for secret in [
        SEED.to_string(),
        "run-seed".to_string(),
        "factory-v1".to_string(),
    ] {
        assert!(!r.raw.contains(&secret), "回包泄露 {secret}：{}", r.raw);
    }
    let lines: Vec<Vec<String>> = std::fs::read_to_string(&log)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let reader = lines
        .iter()
        .find(|a| a.contains(&"--world-read-only".to_string()))
        .expect("应启动只读连接");
    let pos = reader
        .iter()
        .position(|a| a == "--world-read-run")
        .expect("只读连接必须绑定运行");
    assert_eq!(
        reader[pos + 1],
        format!("run-seed-{SEED}"),
        "绑定的是带种子的那个运行"
    );
    assert!(
        !reader.contains(&SEED.to_string()),
        "种子不得出现在只读连接的参数里"
    );
    // 只读连接里读别的运行被拒绝（写工具不存在于只读通道，替身同样返回未知工具）
    let other = s
        .state
        .world
        .raw_call_for_tests("get_run", json!({"run_id": "base-run"}))
        .await
        .unwrap();
    assert_eq!(other["code"], "RUN_NOT_FOUND");
    let write = s
        .state
        .world
        .raw_call_for_tests("advance_to", json!({"run_id": "x", "target_minute": 1}))
        .await
        .unwrap();
    assert_eq!(write["code"], "UNKNOWN_TOOL");
}

#[tokio::test]
async fn 只读通道自检失败时启动失败() {
    let tmp = tempfile::tempdir().unwrap().keep();
    let bin = fake_bin(&tmp, &[("FAKE_READ_FAIL", "1")]);
    let err = match start(&config(bin, Some(FP), None), &tmp.join("mom")).await {
        Ok(_) => panic!("自检失败必须拒绝启动"),
        Err(e) => e,
    };
    assert_eq!(err.code.as_str(), "E_WORLD_UNAVAILABLE");
}

#[tokio::test]
async fn 运行中通道断开后报来源不可用而其余接口正常() {
    // 替身的只读连接回答 1 次（启动时的自检）后退出，模拟运行中断线
    let (s, _) = connected(&[("FAKE_DIE_AFTER_CALLS", "1")], Some(FP), None).await;
    let c = s.cookie().await;
    let r = s.get("/api/world/clock", &c).await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{}", r.raw);
    assert_eq!(r.json["code"], "E_WORLD_UNAVAILABLE");
    // 其余接口不受影响，且这次失败留了痕
    assert_eq!(s.get("/api/health", &c).await.status, StatusCode::OK);
    assert_eq!(s.audit().last().unwrap().0, 0);
}

#[tokio::test]
async fn 能力目录登记了世界时钟的读能力() {
    let s = Server::new(WorldState::disabled());
    let c = s.cookie().await;
    let r = s.get("/api/world/capabilities", &c).await;
    assert_eq!(r.status, StatusCode::OK);
    let cap = &r.json["data"]["capabilities"][0];
    assert_eq!(cap["id"], "world.clock");
    assert_eq!(cap["world_type"], "simulation");
    assert_eq!(cap["effect"], "read");
    assert_eq!(cap["granularity"], "虚拟分钟");
    assert!(cap["fields"].as_array().unwrap().contains(&json!("clock")));
}

#[tokio::test]
async fn 世界接口没有任何写方法() {
    let s = Server::new(WorldState::disabled());
    let c = s.cookie().await;
    for method in ["POST", "PUT", "PATCH", "DELETE"] {
        let r = s
            .call(
                method,
                "/api/world/clock",
                &[("cookie", &c), ("origin", ORIGIN)],
                Some(json!({})),
            )
            .await;
        assert_eq!(
            r.status,
            StatusCode::METHOD_NOT_ALLOWED,
            "{method} 应被拒绝"
        );
    }
}

// ───────────── 以下用真实 MOM-MCP（默认忽略；make test-world 运行）─────────────

/// 真实 MOM-MCP 的路径；没设置就明确失败，不静默跳过。
fn real_bin() -> PathBuf {
    PathBuf::from(
        std::env::var("AGENTDECK_MOM_BIN")
            .expect("请设置 AGENTDECK_MOM_BIN（make test-world 会设置）"),
    )
}

/// 用真实 MOM-MCP 按给定种子启动一台服务端。
async fn real_server(seed: u64) -> Server {
    let dir = tempfile::tempdir().unwrap().keep();
    let mut cfg = config(real_bin(), None, None);
    cfg.seed = seed;
    Server::new(
        start(&cfg, &dir.join("mom"))
            .await
            .expect("真实 MOM-MCP 启动失败"),
    )
}

#[tokio::test]
#[ignore = "需要真实 MOM-MCP：用 make test-world 运行"]
async fn 真实_只读通道时钟可读且同种子两次启动读数一致() {
    let (a, b) = (real_server(42).await, real_server(42).await);
    let (ca, cb) = (a.cookie().await, b.cookie().await);
    let ra = a.get("/api/world/clock", &ca).await;
    assert_eq!(ra.status, StatusCode::OK, "{}", ra.raw);
    assert_eq!(ra.json["data"]["simulated"], true);
    assert_eq!(ra.json["data"]["scenario"], "wa-cnc");
    // 同一台连续读两次一致；两台（两个独立运行）同种子也一致
    assert_eq!(a.get("/api/world/clock", &ca).await.json, ra.json);
    assert_eq!(b.get("/api/world/clock", &cb).await.json, ra.json);
    // a 上读了两次，留痕两条
    assert_eq!(a.audit().len(), 2);
}

#[tokio::test]
#[ignore = "需要真实 MOM-MCP：用 make test-world 运行"]
async fn 真实_绑定只允许读自己的运行且只读通道没有写工具() {
    let s = real_server(42).await;
    let other = s
        .state
        .world
        .raw_call_for_tests("get_run", json!({"run_id": "no-such-run"}))
        .await
        .unwrap();
    assert_eq!(
        (other["ok"].clone(), other["code"].clone()),
        (json!(false), json!("RUN_NOT_FOUND"))
    );
    // 写工具在只读通道里不存在：返回未知工具，而不是执行
    let write = s
        .state
        .world
        .raw_call_for_tests("advance_to", json!({"run_id": "x", "target_minute": 1}))
        .await
        .unwrap();
    assert_eq!(write["ok"], false);
    assert_eq!(write["code"], "UNKNOWN_TOOL");
}

#[tokio::test]
#[ignore = "需要真实 MOM-MCP：用 make test-world 运行"]
async fn 真实_指纹不一致时拒绝启动() {
    let dir = tempfile::tempdir().unwrap().keep();
    let wrong =
        "factory-v1:sha256:0000000000000000000000000000000000000000000000000000000000000000";
    let err = match start(&config(real_bin(), Some(wrong), None), &dir.join("mom")).await {
        Ok(_) => panic!("指纹不一致必须拒绝启动"),
        Err(e) => e,
    };
    assert_eq!(err.code.as_str(), "E_WORLD_FINGERPRINT");
    assert!(
        err.message.contains("期望") && err.message.contains("实际") && err.message.contains("…")
    );
}
