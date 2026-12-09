+++
id = "12"
title = "驳回、搁置、忽略"
status = "ready-for-agent"
issue = 13   # GitHub issue 编号（工作队列；规格以本文件为准）
assignee = "bot-2"
risk = "R2"
blocked_by = ["08"]
features = ["AD-F04"]
cases = []
screens = ["AD-X03"]
mom_mcp = []
mock = ""  # 用 Mock 顶替的 MOM-MCP 能力；空表示无
user_decides = [
]
scope = []   # 可改范围；01 合并、目录结构确认后补全，且必须在开工前补好
escalate_if = [
  "需要为 P0 增加搁置时（设计禁止）",
]
+++
# 12: 驳回、搁置、忽略

**What to build:** 人在批准卡上可以驳回；驳回后选择退回方案拟订、搁置或忽略，每种选择都按规则记录。

**Blocked by:** 08

**Status:** ready-for-agent

- [ ] 驳回后可选：退回方案拟订、搁置、忽略
- [ ] 搁置必须填原因并由用户输入到期时间，无默认值；P0 不可搁置
- [ ] 忽略必须有明确原因
- [ ] P0 驳回后只能关闭并记录原因
- [ ] 搁置到期或同一设备再次出现更高级系统事件时，业务事件回到方案拟订
- [ ] 驳回、搁置、忽略都写入决策记录
