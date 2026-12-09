//! 后台控制命令行（工单 05）：在本机选场景、启动、停止、调速、重置仿真世界。
//!
//! 用法：
//!   agentdeck-ctl [--data-dir 目录] [--yes] <命令>
//! 命令：
//!   status            看当前是否在运行、调速比例、世界分钟
//!   scenario <场景>   选场景（M1 只有 wa-cnc；等于重新打开，要确认）
//!   start             启动（须先设置过调速比例）
//!   stop              停止
//!   speed <数>        调速，单位“每秒推进的虚拟分钟数”；会先列出待批准卡并要求确认
//!   reset             重置回第 1 天 00:00（要确认）
//!
//! 每条命令都要输入与桌面登录相同的口令：在终端里会提示输入（不回显）；
//! 不是终端（如脚本里）时，从标准输入的第一行读。口令只发给本机管理套接字，不写文件、不打印。
//! 套接字在数据目录的 control/ 下（见 `features::control`），只有本机同一登录用户连得上。
//! 需要确认的命令：先打印说明和待批准卡，终端里输入 y 才继续；`--yes` 跳过询问
//! （说明和待批准卡仍然会打印出来）。

use agentdeck_server::features::control::socket_path;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, IsTerminal, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

/// 打印原因并以给定退出码结束。
fn die(code: u8, msg: &str) -> ExitCode {
    eprintln!("失败：{msg}");
    ExitCode::from(code)
}

/// 读口令：终端里关闭回显提示输入；否则读标准输入第一行。
fn read_passphrase() -> Result<String, String> {
    let stdin = std::io::stdin();
    let mut line = String::new();
    if stdin.is_terminal() {
        eprint!("口令：");
        let _ = std::io::stderr().flush();
        // 关闭回显：用系统自带的 stty，避免引入第三方库；读完立刻恢复
        let _ = Command::new("stty").arg("-echo").status();
        let r = stdin.lock().read_line(&mut line);
        let _ = Command::new("stty").arg("echo").status();
        eprintln!();
        r.map_err(|e| format!("读口令失败：{e}"))?;
    } else {
        stdin
            .lock()
            .read_line(&mut line)
            .map_err(|e| format!("读口令失败：{e}"))?;
    }
    Ok(line.trim_end_matches(['\r', '\n']).to_string())
}

/// 向套接字发一条命令，收一行回包。
fn send(sock: &PathBuf, req: &Value) -> Result<Value, String> {
    let mut stream = UnixStream::connect(sock).map_err(|e| {
        format!(
            "连不上后台管理套接字 {}：{e}。服务端没启动，或没接入仿真世界（用 make up-world 启动）",
            sock.display()
        )
    })?;
    stream
        .write_all(format!("{req}\n").as_bytes())
        .map_err(|e| format!("发送失败：{e}"))?;
    let mut line = String::new();
    BufReader::new(stream)
        .read_line(&mut line)
        .map_err(|e| format!("接收失败：{e}"))?;
    serde_json::from_str(&line).map_err(|_| "服务端回包不是有效的 JSON".to_string())
}

/// 打印确认说明和待批准卡（每条含剩余有效期）。
fn print_confirm(reply: &Value) {
    println!("需要确认：{}", reply["message"].as_str().unwrap_or(""));
    if let Some(list) = reply["pending_approvals"].as_array() {
        if list.is_empty() {
            println!("待批准卡：当前没有");
        } else {
            println!("待批准卡（共 {} 张）：", list.len());
            for a in list {
                println!(
                    "  - {}（{}），剩余有效期 {} 虚拟分钟",
                    a["title"].as_str().unwrap_or("?"),
                    a["case_id"].as_str().unwrap_or("?"),
                    a["expires_in_minutes"]
                );
            }
        }
    }
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut data_dir =
        PathBuf::from(std::env::var("AGENTDECK_DATA_DIR").unwrap_or_else(|_| "data".into()));
    let mut yes = false;
    // 先取出选项，剩下的是命令和它的参数
    let mut rest = Vec::new();
    while !args.is_empty() {
        let a = args.remove(0);
        match a.as_str() {
            "--yes" => yes = true,
            "--data-dir" if !args.is_empty() => data_dir = PathBuf::from(args.remove(0)),
            _ => rest.push(a),
        }
    }
    let Some(command) = rest.first().cloned() else {
        return die(
            64,
            "缺少命令。可用：status | scenario <场景> | start | stop | speed <数> | reset",
        );
    };
    let mut req = json!({"command": command});
    match (command.as_str(), rest.get(1)) {
        ("speed", Some(v)) => match v.parse::<f64>() {
            Ok(n) => req["speed"] = json!(n),
            Err(_) => return die(64, "speed 后面要跟一个数，例如 speed 30"),
        },
        ("speed", None) => return die(64, "speed 后面要跟一个数，例如 speed 30"),
        ("scenario", Some(v)) => req["scenario"] = json!(v),
        ("scenario", None) => return die(64, "scenario 后面要跟场景，例如 scenario wa-cnc"),
        ("status" | "start" | "stop" | "reset", _) => {}
        (other, _) => return die(64, &format!("不认识的命令：{other}")),
    }

    let passphrase = match read_passphrase() {
        Ok(p) => p,
        Err(e) => return die(1, &e),
    };
    req["passphrase"] = json!(passphrase);
    let sock = socket_path(&data_dir);
    let mut reply = match send(&sock, &req) {
        Ok(r) => r,
        Err(e) => return die(1, &e),
    };

    // 需要确认：打印说明，征得同意后带令牌再发一次
    if reply["code"] == "E_CONTROL_CONFIRM" {
        print_confirm(&reply);
        let agreed = if yes {
            true
        } else if std::io::stdin().is_terminal() {
            eprint!("输入 y 确认，其他任意键取消：");
            let _ = std::io::stderr().flush();
            let mut ans = String::new();
            let _ = std::io::stdin().lock().read_line(&mut ans);
            ans.trim().eq_ignore_ascii_case("y")
        } else {
            return die(3, "需要确认，但当前不是终端；确认无误请加 --yes 重新运行");
        };
        if !agreed {
            return die(3, "已取消，没有任何改动");
        }
        req["confirm_token"] = reply["confirm_token"].clone();
        reply = match send(&sock, &req) {
            Ok(r) => r,
            Err(e) => return die(1, &e),
        };
    }

    if reply["status"] == "success" {
        println!("成功：{}", reply["data"]);
        ExitCode::SUCCESS
    } else {
        let code = reply["code"].as_str().unwrap_or("?");
        let msg = reply["message"].as_str().unwrap_or("");
        // 口令被拒用退出码 2，便于脚本区分
        die(
            if code == "E_CONTROL_DENIED" { 2 } else { 1 },
            &format!("{code}：{msg}"),
        )
    }
}
