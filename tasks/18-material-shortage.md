+++
id = "18"
title = "缺料业务事件：先做能做的工单"
status = "ready-for-agent"
issue = 21   # GitHub issue 编号（工作队列；规格以本文件为准）
assignee = "bot-1"
risk = "R2"
blocked_by = ["08"]
features = ["AD-F04", "AD-F05", "AD-F15"]
cases = ["B1"]
screens = ["AD-X02"]
mom_mcp = ["R7"]
mock = "缺料事件与派工顺序读取（缺料事件在 MOM-MCP 哪项需求下提供尚不清楚）"  # 用 Mock 顶替的 MOM-MCP 能力；空表示无
user_decides = [
]
scope = []   # 可改范围；01 合并、目录结构确认后补全，且必须在开工前补好
escalate_if = [
  "缺料事件来源在 MOM-MCP 没有对应需求编号时：停下报告，由 bot-0 协调，不自行猜测",
  "需要新增“催料”执行通道时（设计未定，只显示缺口）",
]
+++
# 18: 缺料业务事件：先做能做的工单

**What to build:** 某工序缺料时生成缺料业务事件；人批准“先做能做的工单”，批准后回读派工顺序已改变。“催料”没有可用的写动作，显示为缺口。

**Blocked by:** 08

**Status:** ready-for-agent

- [ ] “催料”显示为缺口，不可批准
- [ ] 候选方案“先做能做的工单”由程序给出
- [ ] 批准后回读派工顺序改变
- [ ] 业务事件与决策留痕与 09 一致
- [ ] 能力缺口登记进缺口台账（与 16 同一口径）
