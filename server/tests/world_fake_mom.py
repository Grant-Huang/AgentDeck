#!/usr/bin/env python3
"""测试替身：模拟 MOM-MCP 的行分隔 JSON-RPC 接口（只覆盖工单 03 用到的工具）。

只给 `server/tests/world_flow.rs` 用，用来测协议、失败场景、指纹比对等“真实 MOM-MCP 不方便制造”的情况。
真实世界的往返由 `world_real.rs`（需 AGENTDECK_MOM_BIN）和浏览器冒烟测试覆盖，不用本替身。

行为由环境变量控制：
- FAKE_FINGERPRINT：受信回执里的指纹；设为 none 表示不返回指纹
- FAKE_CLOCK：只读通道返回的世界分钟（默认 0）
- FAKE_READ_FAIL：设为 1 时，只读通道的 get_run 返回业务失败
- FAKE_LOG：若设置，把每次启动的命令行参数追加写到该文件（用来核对种子与绑定参数）
- FAKE_DIE_AFTER_CALLS：设为 N 时，只读通道回答 N 次工具调用后退出（模拟运行中断线）
"""
import json
import os
import sys

args = sys.argv[1:]
log = os.environ.get("FAKE_LOG")
if log:
    with open(log, "a", encoding="utf-8") as f:
        f.write(json.dumps(args, ensure_ascii=False) + "\n")


def flag_value(name):
    return args[args.index(name) + 1] if name in args else None


bound_run = flag_value("--world-read-run")
read_only = "--world-read-only" in args
fingerprint = os.environ.get("FAKE_FINGERPRINT", "factory-v1:sha256:" + "ab" * 32)


def reply(msg_id, result):
    sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": msg_id, "result": result}) + "\n")
    sys.stdout.flush()


def tool(name, a):
    base = {"ok": True}
    if name in ("create_mes_settings_draft", "activate_mes_settings_draft"):
        return base
    if name == "preview_mes_settings_draft":
        return {**base, "candidate_fingerprint": "candidate"}
    if name == "open_scenario":
        out = {**base, "run_id": "base-run", "clock": 0}
    elif name == "open_from_base":
        out = {**base, "run_id": "run-seed-%s" % a.get("seed"), "committed_minute": 0}
    elif name == "get_run":
        if a.get("run_id") != bound_run:
            return {"ok": False, "code": "RUN_NOT_FOUND", "field": "run_id"}
        if os.environ.get("FAKE_READ_FAIL") == "1":
            return {"ok": False, "code": "RUN_UNAVAILABLE"}
        return {**base, "run_id": bound_run, "clock": int(os.environ.get("FAKE_CLOCK", "0")),
                "scenario_id": "wa-cnc", "version": 1}
    else:
        return {"ok": False, "code": "UNKNOWN_TOOL"}
    if fingerprint != "none":
        out["scenario_fingerprint"] = fingerprint
    return out


calls_done = 0
for line in sys.stdin:
    msg = json.loads(line)
    method = msg.get("method")
    if method == "initialize":
        reply(msg["id"], {"protocolVersion": "2025-06-18", "capabilities": {"tools": {}},
                          "serverInfo": {"name": "fake-mom", "version": "0"}})
    elif method == "tools/call":
        p = msg["params"]
        reply(msg["id"], {"structuredContent": tool(p["name"], p["arguments"])})
        calls_done += 1
        limit = os.environ.get("FAKE_DIE_AFTER_CALLS")
        if read_only and limit and calls_done >= int(limit):
            sys.exit(0)
