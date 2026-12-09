//! 后台控制命令的测试（工单 05，风险 R3）。
//! 世界来源用 03 的测试替身 `world_fake_mom.py`（带共享状态目录，模拟真实 MOM-MCP 里
//! 受信通道推进、只读通道读到新时钟）。不碰真实口令之外的任何凭证。
//! 覆盖工单验收项：四类命令可用、无口令或错口令被拒并留痕且世界无变化、
//! 桌面（HTTP）没有任何控制入口、调速前确认（列出待批准卡）、重置须再次确认、
//! 首页时钟随命令变化且仍只读。

use agentdeck_server::app::{build_router, AppState};
use agentdeck_server::features::control::{socket, Controller, Request};
use agentdeck_server::features::world::launch::{start_with_control, WorldConfig};
use axum::body::Body;
use axum::http::{header, HeaderMap, Request as HttpRequest, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tower::ServiceExt;

const HOST: &str = "127.0.0.1:8787";
const ORIGIN: &str = "http://127.0.0.1:5173";
const PASS: &str = "correct-horse-battery";
const WRONG: &str = "wrong-passphrase-123";
const TICK: Duration = Duration::from_millis(40);

/// 一台完整的“后台 + 桌面”：状态、控制器、HTTP 路由。
struct Rig {
    state: Arc<AppState>,
    controller: Arc<Controller>,
    app: Router,
    dir: PathBuf,
}

fn fake_bin(dir: &std::path::Path, extra_env: &[(&str, &str)]) -> PathBuf {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/world_fake_mom.py");
    let state = dir.join("fake-state");
    std::fs::create_dir_all(&state).unwrap();
    let path = dir.join("fake.sh");
    let mut exports = format!("export FAKE_STATE='{}'\n", state.display());
    for (k, v) in extra_env {
        exports.push_str(&format!("export {k}='{v}'\n"));
    }
    std::fs::write(
        &path,
        format!("#!/bin/sh\n{exports}exec python3 '{script}' \"$@\"\n"),
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

impl Rig {
    async fn new() -> Rig {
        Rig::new_with(&[]).await
    }

    /// `extra_env`：给测试替身加的环境变量（如制造推进失败）。
    async fn new_with(extra_env: &[(&str, &str)]) -> Rig {
        let dir = tempfile::tempdir().unwrap().keep();
        let cfg = WorldConfig {
            mom_bin: fake_bin(&dir, extra_env),
            site: "SITE-A".into(),
            seed: 7,
            expected_fingerprint: None,
            sim_speed: None,
        };
        let (world, controller) = start_with_control(&cfg, &dir.join("mom")).await.unwrap();
        let mut state = AppState::open(&dir.join("data")).unwrap();
        state.world = world;
        let state = Arc::new(state);
        let controller = Arc::new(controller);
        controller.clone().spawn_scheduler(state.clone(), TICK);
        let app = build_router(state.clone());
        let rig = Rig {
            state,
            controller,
            app,
            dir,
        };
        rig.set_passphrase().await;
        rig
    }

    async fn http(
        &self,
        method: &str,
        path: &str,
        extra: &[(&str, &str)],
    ) -> (StatusCode, HeaderMap, Value) {
        let mut b = HttpRequest::builder()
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
        (
            status,
            headers,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    /// 首次设置桌面口令，并返回登录 cookie。
    async fn set_passphrase(&self) -> String {
        let (st, h, _) = self
            .http("POST", "/api/auth/setup", &[("origin", ORIGIN)])
            .await;
        assert_eq!(st, StatusCode::OK);
        h.get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_string()
    }

    async fn cookie(&self) -> String {
        let (_, h, _) = self
            .http("POST", "/api/auth/login", &[("origin", ORIGIN)])
            .await;
        h.get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_string()
    }

    /// 首页读到的世界时钟（虚拟分钟）。
    async fn clock(&self) -> u64 {
        let c = self.cookie().await;
        let (st, _, j) = self
            .http("GET", "/api/world/clock", &[("cookie", &c)])
            .await;
        assert_eq!(st, StatusCode::OK, "{j}");
        j["data"]["clock"]["minute"].as_u64().unwrap()
    }

    async fn speed_on_page(&self) -> Value {
        let c = self.cookie().await;
        self.http("GET", "/api/world/clock", &[("cookie", &c)])
            .await
            .2["data"]["speed_ratio"]
            .clone()
    }

    /// 发一条后台命令。
    async fn cmd(&self, pass: Option<&str>, body: Value) -> Value {
        let mut v = body;
        if let Some(p) = pass {
            v["passphrase"] = json!(p);
        }
        let req: Request = serde_json::from_value(v).unwrap();
        self.controller.handle(&self.state, req).await
    }

    /// 需要确认的命令：先拿确认令牌，再带令牌执行。
    async fn confirmed(&self, body: Value) -> Value {
        let first = self.cmd(Some(PASS), body.clone()).await;
        assert_eq!(first["code"], "E_CONTROL_CONFIRM", "应先要求确认：{first}");
        let mut again = body;
        again["confirm_token"] = first["confirm_token"].clone();
        self.cmd(Some(PASS), again).await
    }

    /// 留痕里 event 以 control_ 开头的行。
    fn audit(&self) -> Vec<(String, String)> {
        self.state
            .core
            .read(|c| {
                let mut st = c.prepare(
                    "SELECT event, detail FROM auth_audit WHERE event LIKE 'control_%' ORDER BY id",
                )?;
                let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
                rows.collect::<Result<Vec<_>, _>>()
            })
            .unwrap()
    }
}

async fn settle() {
    tokio::time::sleep(TICK * 8).await;
}

#[tokio::test]
async fn 不输入口令或口令错误被拒绝并留痕且世界无变化() {
    let r = Rig::new().await;
    r.confirmed(json!({"command": "speed", "speed": 600})).await;
    for pass in [None, Some(WRONG)] {
        for body in [
            json!({"command": "start"}),
            json!({"command": "stop"}),
            json!({"command": "speed", "speed": 5}),
            json!({"command": "reset"}),
            json!({"command": "scenario", "scenario": "wa-cnc"}),
            json!({"command": "status"}),
        ] {
            let out = r.cmd(pass, body).await;
            assert_eq!(out["status"], "error");
            assert_eq!(out["code"], "E_CONTROL_DENIED", "{out}");
        }
    }
    settle().await;
    // 世界没有任何变化：没启动、速度还是原来的 600、时钟没动
    assert_eq!(r.clock().await, 0);
    assert_eq!(r.speed_on_page().await, json!(600.0));
    // 12 次被拒都留了痕，且痕里不含任何口令
    let denied: Vec<_> = r
        .audit()
        .into_iter()
        .filter(|(e, _)| e == "control_denied")
        .collect();
    assert_eq!(denied.len(), 12);
    for (_, detail) in r.audit() {
        assert!(
            !detail.contains(PASS) && !detail.contains(WRONG),
            "留痕含口令：{detail}"
        );
    }
}

#[tokio::test]
async fn 桌面没有任何控制入口且登录态不能代替口令() {
    let r = Rig::new().await;
    let c = r.cookie().await;
    for path in [
        "/api/control",
        "/api/control/speed",
        "/api/world/control",
        "/api/admin/reset",
    ] {
        for method in ["GET", "POST"] {
            let (st, _, _) = r
                .http(method, path, &[("cookie", &c), ("origin", ORIGIN)])
                .await;
            assert!(
                st == StatusCode::NOT_FOUND || st == StatusCode::METHOD_NOT_ALLOWED,
                "{method} {path} 不应存在，却返回 {st}"
            );
        }
    }
    // 世界读接口仍是只读：没有写方法
    let (st, _, _) = r
        .http(
            "POST",
            "/api/world/clock",
            &[("cookie", &c), ("origin", ORIGIN)],
        )
        .await;
    assert_eq!(st, StatusCode::METHOD_NOT_ALLOWED);
    // Agent 工具面（只读通道）调用推进被拒绝，时钟不变
    let w = r
        .state
        .world
        .raw_call_for_tests("advance_to", json!({"run_id": "x", "target_minute": 99}))
        .await
        .unwrap();
    assert_eq!(w["code"], "UNKNOWN_TOOL");
    assert_eq!(r.clock().await, 0);
}

#[tokio::test]
async fn 调速前要确认并列出待批准卡_确认后首页调速比例随之变化() {
    let r = Rig::new().await;
    assert!(
        r.speed_on_page().await.is_null(),
        "没设置过调速，应显示未知"
    );
    let first = r
        .cmd(Some(PASS), json!({"command": "speed", "speed": 30}))
        .await;
    assert_eq!(first["code"], "E_CONTROL_CONFIRM");
    // 此时没有待批准卡：列表为空，但字段必须在
    assert_eq!(first["pending_approvals"], json!([]));
    assert!(first["confirm_token"].as_str().unwrap().len() >= 32);
    // 确认前没有生效
    assert!(r.speed_on_page().await.is_null());
    let mut again = json!({"command": "speed", "speed": 30});
    again["confirm_token"] = first["confirm_token"].clone();
    let done = r.cmd(Some(PASS), again).await;
    assert_eq!(done["status"], "success", "{done}");
    assert_eq!(r.speed_on_page().await, json!(30.0));
}

#[tokio::test]
async fn 确认令牌只对原命令有效且只能用一次() {
    let r = Rig::new().await;
    let first = r
        .cmd(Some(PASS), json!({"command": "speed", "speed": 5}))
        .await;
    let token = first["confirm_token"].clone();
    // 拿“speed 5”的令牌去执行“speed 900”：拒绝
    let swapped = r
        .cmd(
            Some(PASS),
            json!({"command": "speed", "speed": 900, "confirm_token": token}),
        )
        .await;
    assert_eq!(swapped["status"], "error");
    assert!(r.speed_on_page().await.is_null());
    // 原命令用令牌成功一次，再用同一令牌：拒绝
    let first = r
        .cmd(Some(PASS), json!({"command": "speed", "speed": 5}))
        .await;
    let ok = r
        .cmd(
            Some(PASS),
            json!({"command": "speed", "speed": 5, "confirm_token": first["confirm_token"]}),
        )
        .await;
    assert_eq!(ok["status"], "success");
    let replay = r
        .cmd(
            Some(PASS),
            json!({"command": "speed", "speed": 5, "confirm_token": first["confirm_token"]}),
        )
        .await;
    assert_eq!(replay["status"], "error");
    // 令牌也不能跨口令使用：错口令带正确令牌仍被拒
    let first = r
        .cmd(Some(PASS), json!({"command": "speed", "speed": 6}))
        .await;
    let wrong = r
        .cmd(
            Some(WRONG),
            json!({"command": "speed", "speed": 6, "confirm_token": first["confirm_token"]}),
        )
        .await;
    assert_eq!(wrong["code"], "E_CONTROL_DENIED");
}

#[tokio::test]
async fn 速度不合法被拒绝() {
    let r = Rig::new().await;
    for bad in [json!(0), json!(-1), json!(100000), json!(null)] {
        let out = r
            .cmd(Some(PASS), json!({"command": "speed", "speed": bad}))
            .await;
        assert_eq!(out["code"], "E_BAD_REQUEST", "{bad}：{out}");
    }
}

#[tokio::test]
async fn 启动停止后首页时钟随之推进和停住() {
    let r = Rig::new().await;
    // 没设置速度就启动：拒绝，说明原因
    let early = r.cmd(Some(PASS), json!({"command": "start"})).await;
    assert_eq!(early["code"], "E_BAD_REQUEST");
    r.confirmed(json!({"command": "speed", "speed": 600})).await;
    assert_eq!(r.clock().await, 0, "只调速不启动，时钟不动");
    let started = r.cmd(Some(PASS), json!({"command": "start"})).await;
    assert_eq!(started["status"], "success", "{started}");
    settle().await;
    let t1 = r.clock().await;
    assert!(t1 > 0, "启动后时钟应推进，实际 {t1}");
    let stopped = r.cmd(Some(PASS), json!({"command": "stop"})).await;
    assert_eq!(stopped["status"], "success");
    settle().await; // 等在途的一拍走完
    let t2 = r.clock().await;
    settle().await;
    assert_eq!(r.clock().await, t2, "停止后时钟不应再变");
    assert!(t2 >= t1);
}

#[tokio::test]
async fn 推进失败时调度停下并留痕_不反复重试() {
    let r = Rig::new_with(&[("FAKE_ADVANCE_FAIL", "1")]).await;
    r.confirmed(json!({"command": "speed", "speed": 600})).await;
    r.cmd(Some(PASS), json!({"command": "start"})).await;
    settle().await;
    let st = r.cmd(Some(PASS), json!({"command": "status"})).await;
    assert_eq!(st["data"]["running"], false, "推进失败后应已停止：{st}");
    assert_eq!(r.clock().await, 0);
    let errors: Vec<_> = r
        .audit()
        .into_iter()
        .filter(|(e, _)| e == "control_error")
        .collect();
    assert_eq!(errors.len(), 1, "只记一次，不反复重试：{errors:?}");
    // 留痕里不含运行编号和种子
    assert!(!errors[0].1.contains("run-seed"), "{}", errors[0].1);
}

#[tokio::test]
async fn 重置要再次确认_重置后回到起点并保持停止() {
    let r = Rig::new().await;
    r.confirmed(json!({"command": "speed", "speed": 600})).await;
    r.cmd(Some(PASS), json!({"command": "start"})).await;
    settle().await;
    assert!(r.clock().await > 0);
    let done = r.confirmed(json!({"command": "reset"})).await;
    assert_eq!(done["status"], "success", "{done}");
    settle().await;
    assert_eq!(r.clock().await, 0, "重置后回到第 1 天 00:00");
    // 重置后保持停止，速度设置保留
    assert_eq!(r.speed_on_page().await, json!(600.0));
    assert_eq!(r.clock().await, 0);
    let st = r.cmd(Some(PASS), json!({"command": "status"})).await;
    assert_eq!(st["data"]["running"], false);
}

#[tokio::test]
async fn 选场景只收_w_a_且要确认() {
    let r = Rig::new().await;
    let other = r
        .cmd(
            Some(PASS),
            json!({"command": "scenario", "scenario": "assembly"}),
        )
        .await;
    assert_eq!(other["code"], "E_BAD_REQUEST");
    let done = r
        .confirmed(json!({"command": "scenario", "scenario": "wa-cnc"}))
        .await;
    assert_eq!(done["status"], "success", "{done}");
    assert_eq!(r.clock().await, 0);
}

#[tokio::test]
async fn 本机套接字收发且文件权限只允许本人() {
    let r = Rig::new().await;
    let sock = r.dir.join("control.sock");
    let server = socket::serve(r.controller.clone(), r.state.clone(), sock.clone())
        .await
        .unwrap();
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(&sock).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "套接字文件权限应为 600，实际 {mode:o}");
    // 经套接字发一条无口令命令：被拒绝，错误格式统一
    let reply = tokio::task::spawn_blocking({
        let sock = sock.clone();
        move || {
            use std::io::{BufRead, BufReader, Write};
            let mut s = std::os::unix::net::UnixStream::connect(sock).unwrap();
            s.write_all(b"{\"command\":\"status\"}\n").unwrap();
            let mut line = String::new();
            BufReader::new(s).read_line(&mut line).unwrap();
            serde_json::from_str::<Value>(&line).unwrap()
        }
    })
    .await
    .unwrap();
    assert_eq!(reply["status"], "error");
    assert_eq!(reply["code"], "E_CONTROL_DENIED");
    // 带正确口令的 status 成功
    let ok = tokio::task::spawn_blocking({
        let sock = sock.clone();
        move || {
            use std::io::{BufRead, BufReader, Write};
            let mut s = std::os::unix::net::UnixStream::connect(sock).unwrap();
            s.write_all(
                format!("{{\"command\":\"status\",\"passphrase\":\"{PASS}\"}}\n").as_bytes(),
            )
            .unwrap();
            let mut line = String::new();
            BufReader::new(s).read_line(&mut line).unwrap();
            serde_json::from_str::<Value>(&line).unwrap()
        }
    })
    .await
    .unwrap();
    assert_eq!(ok["status"], "success", "{ok}");
    server.abort();
}

/// 运行真实的命令行程序：口令经标准输入（非终端），返回 (退出码, 标准输出, 标准错误)。
async fn run_ctl(data_dir: PathBuf, pass: &str, args: &[&str]) -> (i32, String, String) {
    let (pass, args): (String, Vec<String>) = (
        pass.to_string(),
        args.iter().map(|s| s.to_string()).collect(),
    );
    tokio::task::spawn_blocking(move || {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let mut child = Command::new(env!("CARGO_BIN_EXE_agentdeck-ctl"))
            .arg("--data-dir")
            .arg(data_dir)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(format!("{pass}\n").as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        (
            out.status.code().unwrap(),
            String::from_utf8_lossy(&out.stdout).to_string(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        )
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn 命令行程序_口令校验_确认流程_与首页联动() {
    let r = Rig::new().await;
    let data_dir = r.dir.join("data");
    let sock = agentdeck_server::features::control::socket_path(&data_dir);
    agentdeck_server::features::control::prepare_socket_dir(&sock).unwrap();
    let server = socket::serve(r.controller.clone(), r.state.clone(), sock)
        .await
        .unwrap();

    // 错口令：退出码 2，世界不变，留痕
    let (code, _, err) = run_ctl(data_dir.clone(), WRONG, &["speed", "30", "--yes"]).await;
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("E_CONTROL_DENIED"));
    assert!(r.speed_on_page().await.is_null());
    // 不是终端又没加 --yes：打印待批准卡后拒绝继续（退出码 3），没有改动
    let (code, out, _) = run_ctl(data_dir.clone(), PASS, &["speed", "30"]).await;
    assert_eq!(code, 3);
    assert!(out.contains("待批准卡"), "确认前必须列出待批准卡：{out}");
    assert!(r.speed_on_page().await.is_null());
    // 加 --yes：调速生效，首页显示新的调速比例；说明和待批准卡仍会打印
    let (code, out, err) = run_ctl(data_dir.clone(), PASS, &["speed", "30", "--yes"]).await;
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("待批准卡：当前没有"));
    assert_eq!(r.speed_on_page().await, json!(30.0));
    // 启动 → 首页时钟推进；停止；重置 → 回到起点
    assert_eq!(run_ctl(data_dir.clone(), PASS, &["start"]).await.0, 0);
    settle().await;
    assert!(r.clock().await > 0);
    assert_eq!(run_ctl(data_dir.clone(), PASS, &["stop"]).await.0, 0);
    assert_eq!(
        run_ctl(data_dir.clone(), PASS, &["reset", "--yes"]).await.0,
        0
    );
    settle().await;
    assert_eq!(r.clock().await, 0);
    // 口令从不出现在输出里
    let (_, out, err) = run_ctl(data_dir, PASS, &["status"]).await;
    assert!(!out.contains(PASS) && !err.contains(PASS));
    server.abort();
}
