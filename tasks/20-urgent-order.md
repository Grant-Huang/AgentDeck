+++
id = "20"
title = "急单：调整优先级"
status = "ready-for-agent"
issue = 23   # GitHub issue 编号（工作队列；规格以本文件为准）
assignee = "bot-1"
risk = "R2"
blocked_by = ["08"]
features = ["AD-F04", "AD-F05", "AD-F07"]
cases = ["D1"]
screens = ["AD-X02"]
mom_mcp = ["R5"]
mock = "急单事件与派工优先级、交期读取（R5 未交付前）"  # 用 Mock 顶替的 MOM-MCP 能力；空表示无
user_decides = [
]
scope = []   # 可改范围；01 合并、目录结构确认后补全，且必须在开工前补好
escalate_if = [
  "交期风险的计算口径不明时：停下，不自行定义",
  "派工优先级的写动作在 MOM-MCP 一侧不可用时：停下报告",
]
+++
# 20: 急单：调整优先级

**What to build:** 出现急单时生成业务事件；人批准“调整优先级”，批准后回读急单在派工队列靠前，受影响工单的交期风险随之更新。

**Blocked by:** 08

**Status:** ready-for-agent

- [ ] 批准后回读急单在派工队列靠前
- [ ] 受影响工单的交期风险随之更新，数字由程序计算
- [ ] 业务事件与决策留痕与 09 一致
