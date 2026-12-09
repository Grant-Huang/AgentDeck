+++
id = "10"
title = "批准过期与前提失效"
status = "ready-for-agent"
issue = 11   # GitHub issue 编号（工作队列；规格以本文件为准）
assignee = "bot-2"
risk = "R3"
blocked_by = ["09"]
features = ["AD-F06"]
cases = ["M1-AC05"]
screens = ["AD-X02"]
mom_mcp = ["R3"]
mock = ""  # 用 Mock 顶替的 MOM-MCP 能力；空表示无
user_decides = [
]
scope = []   # 可改范围；01 合并、目录结构确认后补全，且必须在开工前补好
escalate_if = [
  "需要改变“前提不成立则作废”的规则时",
]
+++
# 10: 批准过期与前提失效

**What to build:** 批准卡过了有效期就不能再批；批准后、执行前如果世界变了，前提不再成立，系统不执行、批准作废、展示差异，业务事件回到方案拟订。

**Blocked by:** 09

**Status:** ready-for-agent

- [ ] 过期的卡不可批准，已批准未执行的过期不执行
- [ ] 执行前重新观察并核对前提；不成立则不执行、批准作废
- [ ] 界面展示前后差异，业务事件回到“方案拟订”
- [ ] 世界时钟暂停时有效期同停
- [ ] 每条路径都有自动测试
