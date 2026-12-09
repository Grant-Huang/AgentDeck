#!/usr/bin/env python3
"""工单校验（GOVERNANCE L3“执行隔离”；工单格式参照 mattpocock/skills 的 to-tickets）。退出码 0 = 通过；1 = 有失败项。
检查：必填字段、编号唯一且按依赖顺序（阻塞者编号更小）、依赖存在且无环、引用的功能/用例/画面存在、
正文含必需段落与验收勾选项、正文不写文件路径、可开工（前沿）的工单必须已有可改范围且彼此不重叠。"""
import glob, re, subprocess, sys, tomllib

errs = []; warns = []
def fail(m): errs.append(m)
def warn(m): warns.append(m)

# 共享登记点：所有工单都可能在这里“只追加”（新特性路由、迁移、接口契约、依赖、前端入口）。
# 它们不参与“范围重叠”检查；是否只追加由 PR 审查把关。
SHARED = {"server/src/features/mod.rs", "server/src/db/migrations.rs", "contracts/openapi.yaml",
          "web/src/api/schema.d.ts", "web/src/App.tsx", "web/src/main.tsx", "server/src/app.rs",
          "server/src/error.rs", "Cargo.toml", "Cargo.lock", "server/Cargo.toml",
          "web/package.json", "web/package-lock.json", "docs/registers/ERROR_CODES.md"}

# --online：完成与否以 GitHub issue 为准（PR 写 “Closes #N”，合并时 GitHub 自动关闭 issue），
# 不再需要为“改成 done”单独提 PR。没有 gh 或没登录时退回文件里的 status，并提示。
ONLINE = "--online" in sys.argv
def closed_issues(nums):
    try:
        repo = re.search(r"github\.com[:/](.+?)(?:\.git)?$", subprocess.check_output(["git", "remote", "get-url", "origin"], text=True).strip()).group(1)
        out = subprocess.check_output(["gh", "api", f"repos/{repo}/issues?state=closed&per_page=100", "--jq", ".[]|select(.pull_request==null)|.number"], text=True)
        return {int(x) for x in out.split()} & set(nums)
    except Exception as e:
        warn(f"--online 没取到 issue 状态（{type(e).__name__}），本次只按文件里的 status 判断")
        return set()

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

# 前沿：未完成且阻塞者都已完成。前沿工单的范围彼此不重叠（共享登记点除外）
done = {i for i, t in tasks.items() if t["status"] == "done"}
if ONLINE:
    gone = closed_issues([t["issue"] for t in tasks.values()])
    done |= {i for i, t in tasks.items() if t["issue"] in gone}
# 已完成的工单不再进前沿：文件 status 按决策 048 冻结（只有 01 写过 done），之后完成与否只看 issue 是否关闭，
# 所以判断“未完成”要用 done 集合本身，而不是文件里的 status（否则 --online 会把 issue 已关的工单永远算进前沿）
front = [i for i, t in tasks.items() if i not in done and set(t["blocked_by"]) <= done]
def segs(p): return [s for s in p.split("/") if s != "**"]
def seg_overlap(a, b):
    """一段路径是否可能重叠：字面段须相等；含通配符的段只比较 * 前的字面前缀——
    前缀互不为前缀关系就不可能匹配同一批文件（如 analysis* 与 chat*.rs 不相交，
    而 auth* 与 auth_flow.rs 相交）。"""
    if "*" not in a and "*" not in b:
        return a == b
    if "*" in a and "*" in b:
        fa, fb = a.split("*", 1)[0], b.split("*", 1)[0]
        return fa.startswith(fb) or fb.startswith(fa)
    g, lit = (a, b) if "*" in a else (b, a)
    return lit.startswith(g.split("*", 1)[0])
def overlap(a, b):
    return all(seg_overlap(x, y) for x, y in zip(segs(a), segs(b)))
for i in front:
    if not tasks[i]["scope"]: warn(f"{i} 已可开工但还没有可改范围：领单 bot 须在自己 PR 的第一次提交里填好（只改自己工单的 scope）")
    for pth in tasks[i]["scope"]:
        if pth.split("/")[0] in ("**", "*") and i != "01": fail(f"{i} 的范围不得以通配符开头：{pth}")
for x in range(len(front)):
    for y in range(x + 1, len(front)):
        for pa in tasks[front[x]]["scope"]:
            for pb in tasks[front[y]]["scope"]:
                if pa in SHARED or pb in SHARED: continue
                if overlap(pa, pb): fail(f"{front[x]} 与 {front[y]} 可同时开工，但范围重叠：{pa} ~ {pb}")

uncovered = sorted(CASE - {c for t in tasks.values() for c in t["cases"]})
print(f"工单 {len(tasks)} 张；已完成 {len(done)}；当前可开工（前沿）：" + ("，".join(f"{i}({tasks[i]['assignee']})" for i in front) or "无"))
print(f"尚未被任何工单覆盖的用例 {len(uncovered)} 个：{', '.join(uncovered)}")
for w in warns: print("提示：", w)
print(f"检查完成：{len(errs)} 项失败")
for e in errs: print("错误：", e)
sys.exit(1 if errs else 0)
