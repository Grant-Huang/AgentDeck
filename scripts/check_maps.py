#!/usr/bin/env python3
"""功能地图与体验地图的结构校验（只证明引用完整，不证明功能正确）。
退出码：0 通过；1 有引用断链（失败）。缺测试只提示，不算失败（实现前都是缺的）。"""
import sys, tomllib

def load(p):
    with open(p, "rb") as f:
        return tomllib.load(f)

fm = load("docs/maps/feature-map.toml")
em = load("docs/maps/experience-map.toml")
errs, warns = [], []

feats = {f["id"] for f in fm["feature"]}
screens = {s["id"] for s in em["screen"]}

# ID 必须唯一
for name, items in (("feature", fm["feature"]), ("case", fm["case"]),
                    ("screen", em["screen"]), ("journey", em["journey"])):
    ids = [i["id"] for i in items]
    for d in {x for x in ids if ids.count(x) > 1}:
        errs.append(f"{name} 的 ID 重复：{d}")

# 用例必须引用存在的功能
covered = set()
for c in fm["case"]:
    for f in c["features"]:
        (covered.add(f) if f in feats else errs.append(f"用例 {c['id']} 引用了不存在的功能 {f}"))
    for k in ("given", "steps", "expect", "layers"):
        if not c.get(k):
            errs.append(f"用例 {c['id']} 缺少 {k}")
    if not c.get("tests"):
        warns.append(f"用例 {c['id']} 尚无测试")

# 每个功能至少有一个用例
for f in sorted(feats - covered):
    errs.append(f"功能 {f} 没有任何验收用例")

# 画面必须引用存在的功能、至少一条检查规则
for s in em["screen"]:
    for f in s["features"]:
        if f not in feats:
            errs.append(f"画面 {s['id']} 引用了不存在的功能 {f}")
    if not s["checks"]:
        errs.append(f"画面 {s['id']} 没有检查规则")
    if not s.get("tests"):
        warns.append(f"画面 {s['id']} 尚无界面测试")

# 旅程的步骤必须是存在的画面
for j in em["journey"]:
    for st in j["steps"]:
        if st not in screens:
            errs.append(f"旅程 {j['id']} 引用了不存在的画面 {st}")

print(f"功能 {len(feats)}，用例 {len(fm['case'])}，画面 {len(screens)}，旅程 {len(em['journey'])}")
print(f"提示（缺测试）{len(warns)} 条；错误 {len(errs)} 条")
for e in errs:
    print("错误：", e)
sys.exit(1 if errs else 0)
