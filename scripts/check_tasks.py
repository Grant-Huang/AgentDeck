#!/usr/bin/env python3
"""工单校验（GOVERNANCE L3“执行隔离”；工单格式参照 mattpocock/skills 的 to-tickets）。退出码 0 = 通过；1 = 有失败项。
检查：必填字段、编号唯一且按依赖顺序（阻塞者编号更小）、依赖存在且无环、引用的功能/用例/画面存在、
正文含必需段落与验收勾选项、正文不写文件路径、可开工（前沿）的工单必须已有可改范围且彼此不重叠。"""
import glob, re, sys, tomllib

errs = []
def fail(m): errs.append(m)

fm = tomllib.load(open("docs/maps/feature-map.toml", "rb"))
em = tomllib.load(open("docs/maps/experience-map.toml", "rb"))
FEAT = {f["id"] for f in fm["feature"]}; CASE = {c["id"] for c in fm["case"]}; SCR = {s["id"] for s in em["screen"]}
REQ = ["id","title","status","risk","blocked_by","features","cases","screens","mom_mcp","mock","user_decides","scope","escalate_if","assignee","issue"]
STATUS = ("ready-for-agent", "in-progress", "done")
BOTS = ("bot-1", "bot-2", "bot-3")

tasks = {}
for f in sorted(glob.glob("tasks/[0-9][0-9]-*.md")):
    txt = open(f, encoding="utf-8").read()
    m = re.match(r"\+\+\+\n(.*?)\n\+\+\+\n(.*)", txt, re.S)
    if not m: fail(f"{f} 缺少 +++ 文件头"); continue
    t = tomllib.loads(m.group(1)); body = m.group(2)
    for k in REQ:
        if k not in t: fail(f"{f} 缺少字段 {k}")
    i = t.get("id")
    if not f.split("/")[-1].startswith(f"{i}-"): fail(f"{f} 文件名与 id {i} 不符")
    if i in tasks: fail(f"工单编号重复 {i}")
    tasks[i] = t
    if t.get("status") not in STATUS: fail(f"{i} status 非法：{t.get('status')}")
    if t.get("assignee") not in BOTS: fail(f"{i} assignee 非法：{t.get('assignee')}")
    if t.get("risk") not in ("R0","R1","R2","R3"): fail(f"{i} risk 非法")
    if not (t["features"] or t["cases"]): fail(f"{i} 没有对应功能或用例")
    if not t["escalate_if"]: fail(f"{i} 没写 escalate_if")
    for x in t["features"]:
        if x not in FEAT: fail(f"{i} 引用了不存在的功能 {x}")
    for x in t["cases"]:
        if x not in CASE: fail(f"{i} 引用了不存在的用例 {x}")
    for x in t["screens"]:
        if x not in SCR: fail(f"{i} 引用了不存在的画面 {x}")
    for h in ("**What to build:**", "**Blocked by:**", "**Status:**"):
        if h not in body: fail(f"{i} 正文缺少 {h}")
    if not re.search(r"^- \[[ x]\] ", body, re.M): fail(f"{i} 没有验收勾选项")
    # skill：工单里避免具体文件路径（很快过时）；可改范围放在 scope 字段
    for p in re.findall(r"`([\w./-]+\.(?:rs|ts|tsx|toml|md|py|json|sql|sh))`", body):
        fail(f"{i} 正文写了文件路径 {p}")
    for p in t["scope"]:
        if p.startswith(("docs/PRODUCT", "decisions")): fail(f"{i} 不得改 {p}")

# 同一 bot 同时只能有一张进行中的工单
busy = {}
for i, t in tasks.items():
    if t["status"] == "in-progress":
        if t["assignee"] in busy: fail(f"{t['assignee']} 同时进行 {busy[t['assignee']]} 与 {i}")
        busy[t["assignee"]] = i

# 依赖：存在、无环、阻塞者编号更小（按依赖顺序编号）
def anc(i, seen=()):
    out = set()
    for d in tasks[i]["blocked_by"]:
        if d not in tasks: fail(f"{i} 依赖不存在的工单 {d}"); continue
        if d >= i: fail(f"{i} 的阻塞者 {d} 编号必须更小")
        if d in seen or d == i: fail(f"{i} 的依赖出现环"); continue
        out |= {d} | anc(d, seen + (i,))
    return out
A = {i: anc(i) for i in tasks}

# 前沿：未完成且阻塞者都已完成。前沿工单必须已有范围，且彼此不重叠
done = {i for i, t in tasks.items() if t["status"] == "done"}
front = [i for i, t in tasks.items() if t["status"] != "done" and set(t["blocked_by"]) <= done]
def segs(p): return [s for s in p.split("/") if s != "**"]
def overlap(a, b):
    return all(x == y or "*" in x or "*" in y for x, y in zip(segs(a), segs(b)))
for i in front:
    if not tasks[i]["scope"]: fail(f"{i} 已可开工但没有可改范围（scope）")
for x in range(len(front)):
    for y in range(x + 1, len(front)):
        for pa in tasks[front[x]]["scope"]:
            for pb in tasks[front[y]]["scope"]:
                if overlap(pa, pb): fail(f"{front[x]} 与 {front[y]} 可同时开工，但范围重叠：{pa} ~ {pb}")

uncovered = sorted(CASE - {c for t in tasks.values() for c in t["cases"]})
print(f"工单 {len(tasks)} 张；已完成 {len(done)}；当前可开工（前沿）：" + ("，".join(f"{i}({tasks[i]['assignee']})" for i in front) or "无"))
print(f"尚未被任何工单覆盖的用例 {len(uncovered)} 个：{', '.join(uncovered)}")
print(f"检查完成：{len(errs)} 项失败")
for e in errs: print("错误：", e)
sys.exit(1 if errs else 0)
