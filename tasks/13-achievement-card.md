+++
id = "13"
title = "产量达成率：数字卡"
status = "ready-for-agent"
issue = 14   # GitHub issue 编号（工作队列；规格以本文件为准）
assignee = "bot-3"
risk = "R2"
blocked_by = ["04"]
features = ["AD-F11", "AD-F13"]
cases = ["M1-AC07"]
screens = ["AD-X04"]
mom_mcp = ["R1"]
mock = "工单明细（时间窗内已完工工单的计划量与合格量）在 MOM-MCP 的 #257 交付前用登记过的 Mock 顶替（R1 其余趋势序列已派工，等字段会签）；仿真时钟读真实只读通道"  # 用 Mock 顶替的 MOM-MCP 能力；空表示无
user_decides = [
  "产量达成率的口径：我的草案是“实际合格产出 ÷ 计划产出”，请你确认或修改（decisions/031）",  # 已确认：决策 051（bot-0 代用户确认，2026-12-08），随本工单 PR 划掉
]
scope = [   # 可改范围（按 01 的目录约定）；共享登记点（路由、迁移、契约、依赖、错误码）可按“只追加”改，不用列出
  "server/src/features/analysis/**",
  "server/tests/analysis*",
  "web/src/features/analysis/**",
  "web/tests/analysis*.spec.ts",
  "docs/milestones/M1_SCENARIOS.md",   # 第 4 节“Mock 登记”表追加一行（验收 M1-AC11 要求登记表与代码一致）
]
escalate_if = [
  "需要在分析代码里调用模型（绝对禁止）",
  "数字卡之外的图表类型（后续工单）",
]
+++
# 13: 产量达成率：数字卡

**What to build:** 在专注页上看到一张数字卡：产量达成率，由固定代码算出，标注口径版本、时间窗与“仿真”。同时建立“分析目录”和“图表能力卡”两个登记机制。

**Blocked by:** 04

**Status:** ready-for-agent

- [ ] 分析目录：登记一项分析需要编号、口径版本、所需概念（取自概念词表）；未登记的分析被拒绝
- [ ] 图表能力卡：数字卡已登记；未登记的图类型被拒绝；模型只能指定图类型和数据引用，图中数字全部来自分析代码
- [ ] 数字卡标注口径版本、数据时间窗、“仿真”
- [ ] 分析模块不依赖任何模型调用组件，由依赖检查自动验证
- [ ] 口径经你确认并标注版本后才算登记
