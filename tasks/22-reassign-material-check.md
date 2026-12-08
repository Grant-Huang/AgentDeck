+++
id = "22"
title = "改派同时核对可用与有料"
status = "ready-for-agent"
issue = 25   # GitHub issue 编号（工作队列；规格以本文件为准）
assignee = "bot-2"
risk = "R3"
blocked_by = ["11", "18"]
features = ["AD-F06", "AD-F05"]
cases = ["E2"]
screens = ["AD-X02"]
mom_mcp = ["R3", "R7"]
mock = ""  # 用 Mock 顶替的 MOM-MCP 能力；空表示无
user_decides = [
]
scope = []   # 可改范围；01 合并、目录结构确认后补全，且必须在开工前补好
escalate_if = [
  "第二个前提（有料）的判定来源不明时：停下",
  "需要更多前提种类时：列给你确认",
]
+++
# 22: 改派同时核对可用与有料

**What to build:** 设备故障且改派目标机床缺料时，改派方案同时核对“目标机床可用”与“目标机床有料”两个前提；执行前任一前提不成立，则不执行并展示差异。

**Blocked by:** 11、18

**Status:** ready-for-agent

- [ ] 方案同时展示两个前提及其核对结果
- [ ] 执行前任一前提不成立则不执行，展示前后差异
- [ ] 差异与处理进入决策记录
- [ ] 审查：两名非作者独立审查通过（R3）
