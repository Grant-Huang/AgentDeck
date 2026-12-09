+++
id = "19"
title = "首件检验不合格：扣留批次"
status = "ready-for-agent"
issue = 22   # GitHub issue 编号（工作队列；规格以本文件为准）
assignee = "bot-2"
risk = "R3"
blocked_by = ["08"]
features = ["AD-F04", "AD-F05", "AD-F07"]
cases = ["C1"]
screens = ["AD-X02"]
mom_mcp = ["R4"]
mock = "首件检验与批次状态（R4 未交付前）"  # 用 Mock 顶替的 MOM-MCP 能力；空表示无
user_decides = [
]
scope = []   # 可改范围；01 合并、目录结构确认后补全，且必须在开工前补好
escalate_if = [
  "系统出现“自动放行”的需求时（设计禁止）：停下，不实现",
  "批次状态在 MOM-MCP 一侧无法回读时：停下报告",
]
+++
# 19: 首件检验不合格：扣留批次

**What to build:** 首件检验不合格时生成业务事件；人批准“扣留批次”，系统执行并回读批次处于扣留状态。系统不提供自动放行。

**Blocked by:** 08

**Status:** ready-for-agent

- [ ] 候选方案含扣留、复检、返工
- [ ] 批准后回读批次处于扣留状态
- [ ] 系统不提供任何自动放行的入口或接口，有测试覆盖
- [ ] 业务事件与决策留痕与 09 一致
- [ ] 审查：两名非作者独立审查通过（R3）
