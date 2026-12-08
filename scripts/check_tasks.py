#!/usr/bin/env python3
"""任务单校验（GOVERNANCE L3“执行隔离”）。退出码 0 = 通过；1 = 有失败项。
检查：必填字段、编号唯一、前置任务存在且无环、波次与依赖一致、引用的功能/用例/画面存在、
同时进行的任务路径不重叠、contracts/ 只属 T00、被消费的契约必须来自前置任务。"""
import glob, re, sys, tomllib

errs = []
def fail(m): errs.append(m)

fm = tomllib.load(open("docs/maps/feature-map.toml", "rb"))
em = tomllib.load(open("docs/maps/experience-map.toml", "rb"))
FEAT = {f["id"] for f in fm["feature"]}; CASE = {c["id"] for c in fm["case"]}; SCR = {s["id"] for s in em["screen"]}

REQ = ["id","title","owner","module","risk","wave","status","depends","paths_allowed","features","cases","screens","provides","consumes","escalate_if"]
tasks = {}
for f in sorted(glob.glob("tasks/T*.md")):
    m = re.match(r"\+\+\+\n(.*?)\n\+\+\+\n", open(f, encoding="utf-8").read(), re.S)
    if not m: fail(f"{f} 缺少 +++ 文件头"); continue
    t = tomllib.loads(m.group(1))
    for k in REQ:
        if k not in t: fail(f"{f} 缺少字段 {k}")
    if t.get("id") in tasks: fail(f"任务编号重复 {t.get('id')}")
    tasks[t["id"]] = t
    if t.get("risk") not in ("R0","R1","R2","R3"): fail(f"{t['id']} risk 非法")
    if t["id"] != "T00" and not (t["features"] or t["cases"]): fail(f"{t['id']} 没有对应功能或用例")
    if not t["escalate_if"]: fail(f"{t['id']} 没写 escalate_if")
    for x in t["features"]:
        if x not in FEAT: fail(f"{t['id']} 引用了不存在的功能 {x}")
    for x in t["cases"]:
        if x not in CASE: fail(f"{t['id']} 引用了不存在的用例 {x}")
    for x in t["screens"]:
        if x not in SCR: fail(f"{t['id']} 引用了不存在的画面 {x}")
    if t["id"] != "T00" and any(p.startswith("contracts") for p in t["paths_allowed"]):
        fail(f"{t['id']} 不得改 contracts/（只属 T00）")
    for p in t["paths_allowed"]:
        if p.startswith(("docs/PRODUCT","decisions")): fail(f"{t['id']} 不得改 {p}")

# 负责人必须是 A、B、C 或“协调”；同一负责人在同一波只能有一个任务
OWNERS = {"A", "B", "C", "协调"}
seen = {}
for i, t in tasks.items():
    if t.get("owner") not in OWNERS: fail(f"{i} owner 非法：{t.get('owner')}")
    k = (t.get("owner"), t.get("wave"))
    if k in seen: fail(f"负责人 {k[0]} 在第 {k[1]} 波同时有两个任务：{seen[k]}、{i}")
    seen[k] = i

# 依赖：存在、无环、波次递增
def anc(i, seen=()):
    out = set()
    for d in tasks[i]["depends"]:
        if d not in tasks: fail(f"{i} 依赖不存在的任务 {d}"); continue
        if d == i or d in seen: fail(f"{i} 的依赖出现环"); continue
        out |= {d} | anc(d, seen + (i,))
    return out
A = {i: anc(i) for i in tasks}
for i, t in tasks.items():
    for d in t["depends"]:
        if d in tasks and tasks[d]["wave"] >= t["wave"]: fail(f"{i} 的波次({t['wave']})必须大于前置 {d} 的波次({tasks[d]['wave']})")

# 同时进行（互不为前置）的任务，路径不得重叠
def segs(p): return [s for s in p.split("/") if s != "**"]
def overlap(a, b):
    sa, sb = segs(a), segs(b)
    return all(x == y or "*" in x or "*" in y for x, y in zip(sa, sb))
ids = sorted(tasks)
for x in range(len(ids)):
    for y in range(x + 1, len(ids)):
        i, j = ids[x], ids[y]
        if i in A[j] or j in A[i]: continue
        for pa in tasks[i]["paths_allowed"]:
            for pb in tasks[j]["paths_allowed"]:
                if overlap(pa, pb): fail(f"{i} 与 {j} 可同时进行，但路径重叠：{pa} ~ {pb}")

# 被消费的契约，若是别的任务 provides 的，提供者必须是前置
prov = {p: i for i, t in tasks.items() for p in t["provides"]}
for i, t in tasks.items():
    for c in t["consumes"]:
        if c in prov and prov[c] != i and prov[c] not in A[i]: fail(f"{i} 使用了 {c}，但其提供者 {prov[c]} 不是前置任务")

uncovered = sorted(FEAT - {f for t in tasks.values() for f in t["features"]})
print(f"任务 {len(tasks)} 张；第一批未覆盖的 M1 功能 {len(uncovered)} 个：{', '.join(uncovered)}")
print(f"检查完成：{len(errs)} 项失败")
for e in errs: print("错误：", e)
sys.exit(1 if errs else 0)
