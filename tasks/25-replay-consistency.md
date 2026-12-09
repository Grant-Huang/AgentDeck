+++
id = "25"
title = "仿真回放一致"
status = "ready-for-agent"
issue = 28   # GitHub issue 编号（工作队列；规格以本文件为准）
assignee = "bot-1"
risk = "R2"
blocked_by = ["22", "24"]
features = ["AD-F02", "AD-F07", "AD-F17"]
cases = ["M1-AC03"]
screens = []
mom_mcp = []
mock = ""  # 用 Mock 顶替的 MOM-MCP 能力；空表示无
user_decides = [
]
scope = []   # 可改范围；01 合并、目录结构确认后补全，且必须在开工前补好
escalate_if = [
  "两次运行出现差异且原因不明时：停下报告，不调整容差掩盖",
  "需要改 MOM-MCP 才能保证确定性时：停下，由 bot-0 协调",
]
+++
# 25: 仿真回放一致

**What to build:** 同一场景、同一种子、同一批决策（含施加的虚拟分钟），各运行两次到同一虚拟分钟，业务事件、批准、动作账本、分析结果逐项一致。

**Blocked by:** 22、24

**Status:** ready-for-agent

- [ ] 两次运行的业务事件、批准、动作账本、分析结果逐项一致
- [ ] 差异能定位到具体条目并输出
- [ ] 测试可一条命令重复运行
