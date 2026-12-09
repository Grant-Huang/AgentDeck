#!/usr/bin/env python3
"""文档对齐的自动检查（对应 docs/registers/ALIGNMENT_CHECKLIST.md 里标“自动”的项）。
退出码 0 = 全部通过；1 = 有失败项。只做机械检查，语义对齐仍要人工按清单审。"""
import glob, os, re, sys, tomllib

MAIN = ["PRODUCT", "DESIGN", "MOM_DESK", "SIM_WORLD_FRAMEWORK", "ROADMAP", "GOVERNANCE"]  # 主文档名单；上限 6
errs = []
def fail(code, msg): errs.append(f"[{code}] {msg}")
rd = lambda p: open(p, encoding="utf-8").read()

# S1 主文档数量与名单：docs/ 顶层只能有名单里的文件
top = sorted(os.path.splitext(os.path.basename(p))[0] for p in glob.glob("docs/*.md"))
if top != sorted(MAIN): fail("S1", f"docs/ 顶层文件与主文档名单不一致：{top}")
# S2 每份主文档页首有“范围”句
for n in MAIN:
    if not re.search(r"^\*\*范围\*\*：", rd(f"docs/{n}.md"), re.M): fail("S2", f"{n}.md 缺少“**范围**：”句")

# S3 / L1 链接不断（相对路径；http 不查）
allmd = glob.glob("docs/**/*.md", recursive=True) + ["README.md", "AGENTS.md"]
for f in allmd:
    for m in re.finditer(r"\]\(([^)#\s]+)(#[^)]*)?\)", rd(f)):
        l = m.group(1)
        if l.startswith("http"): continue
        if not os.path.exists(os.path.normpath(os.path.join(os.path.dirname(f), l))): fail("L1", f"{f} 断链：{l}")

# L2 反引号里写的 docs/ 路径必须存在
for f in allmd:
    for m in re.finditer(r"`(docs/[A-Za-z0-9_./-]+\.(?:md|toml))`", rd(f)):
        if not os.path.exists(m.group(1)): fail("L2", f"{f} 写了不存在的路径 {m.group(1)}")

# S4 README 目录覆盖 docs 下全部 md
readme = rd("README.md")
for f in glob.glob("docs/**/*.md", recursive=True):
    if os.path.relpath(f).replace(os.sep, "/") not in readme: fail("S4", f"README 目录缺 {f}")

# D1 决策编号连续、唯一；被引用的存在；被取代的不被引用
dec = sorted(glob.glob("decisions/*.md"))
nums = [int(re.match(r"decisions/\d{4}-\d\d-\d\d-(\d{3})-", d).group(1)) for d in dec]
if nums != list(range(1, len(nums) + 1)): fail("D1", f"决策编号不连续或重复：{nums}")
superseded = {int(re.match(r"decisions/\S+?-(\d{3})-", d).group(1)) for d in dec if re.search(r"^- 状态：已被", rd(d), re.M)}
for f in allmd:
    if f.startswith("docs/inputs"): continue
    for m in re.finditer(r"decisions/(\d{3})|decisions/\d{4}-\d\d-\d\d-(\d{3})", rd(f)):
        n = int(m.group(1) or m.group(2))
        if n > len(nums): fail("D2", f"{f} 引用了不存在的决策 {n:03d}")
        if n in superseded and not f.startswith("decisions/"): fail("D3", f"{f} 引用了已被取代的决策 {n:03d}")

# T1 历史叙述词：主文档只写最新状态，历史在 decisions/ 与 git
HIST = r"原计划|原来的|已改为|已改成|已修正|未修正|并入 M1|取代了|旧版(?!本)"
for f in allmd:
    if f.startswith(("docs/inputs", "docs/registers/OPEN_ISSUES", "docs/registers/ALIGNMENT")) or f in ("AGENTS.md",): continue
    for i, line in enumerate(rd(f).splitlines(), 1):
        if re.search(HIST, line): fail("T1", f"{f}:{i} 含历史叙述：{line[:50]}")

# T2 术语：事项卡（应为业务事件卡）；“模拟”只能用于 mock（模拟 MES / 模拟数据 之类），世界类型一律“仿真”
for f in allmd:
    if f.startswith("docs/inputs"): continue  # 输入资料保留来源原文
    t = rd(f)
    if "事项卡" in t: fail("T2", f"{f} 含“事项卡”，应为“业务事件卡”")
    for i, line in enumerate(t.splitlines(), 1):
        if re.search(r"模拟(世界|车间|工厂|来源|场景|实验|环境)", line) and "decisions/039" not in line:
            fail("T3", f"{f}:{i} “模拟”用于世界类型，应为“仿真”：{line[:50]}")

# N1 级别时限数字只在 MOM_DESK 写
for f in allmd:
    if f in ("docs/MOM_DESK.md",) or f.startswith("docs/inputs"): continue
    if re.search(r"480 分钟|1440 分钟|P1.{0,12}120 分钟", rd(f)): fail("N1", f"{f} 重复写了级别时限数字")

# E1 错误码：文档里出现的 E_ 码必须登记
reg = rd("docs/registers/ERROR_CODES.md")
for f in allmd:
    for c in set(re.findall(r"\bE_[A-Z_]{3,}\b", rd(f))):
        if c not in reg: fail("E1", f"{f} 使用未登记的错误码 {c}")

# M1 地图与 M1 文档对齐：必做场景都有用例；ROADMAP 的 M1 验收项都有 M1-ACxx
fm = tomllib.load(open("docs/maps/feature-map.toml", "rb"))
case_ids = {c["id"] for c in fm["case"]}
must = set(re.findall(r"^\| ([A-G]\d) \|.*\| 必做 \|", rd("docs/milestones/M1_SCENARIOS.md"), re.M))
for s in sorted(must - case_ids): fail("M1", f"必做场景 {s} 在功能地图里没有用例")
m1 = rd("docs/ROADMAP.md").split("## M1")[1].split("## M2")[0]
acc = m1.split("**验收标准**")[1].split("**依赖与风险**")[0]
n_acc = len(re.findall(r"^\d+\. ", acc, re.M))
n_ac = len([c for c in case_ids if c.startswith("M1-AC")])
if n_acc != n_ac: fail("M2", f"ROADMAP M1 验收 {n_acc} 项，功能地图 M1-AC 用例 {n_ac} 个")

print(f"检查完成：{len(errs)} 项失败")
for e in errs: print(e)
sys.exit(1 if errs else 0)
