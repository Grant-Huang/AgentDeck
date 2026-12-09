+++
id = "07"
title = "打开业务事件看详情"
status = "ready-for-agent"
issue = 8   # GitHub issue 编号（工作队列；规格以本文件为准）
assignee = "bot-2"
risk = "R1"
blocked_by = ["06"]
features = ["AD-F04"]
cases = ["M1-AC01"]
screens = ["AD-X02"]
mom_mcp = []
mock = ""  # 用 Mock 顶替的 MOM-MCP 能力；空表示无
user_decides = [
]
scope = []   # 可改范围；01 合并、目录结构确认后补全，且必须在开工前补好
escalate_if = [
  "需要新的业务事件呈现字段（MOM_DESK 之外）时",
]
+++
# 07: 打开业务事件看详情

**What to build:** 点开一个业务事件进入分屏：左侧按 MOM_DESK 的业务事件呈现方式显示，右侧是会话区占位；系统记下“首次查看”时间。

**Blocked by:** 06

**Status:** ready-for-agent

- [ ] 业务事件详情左侧显示 MOM_DESK 规定的业务事件信息
- [ ] 首次查看时间被记录一次，之后不变
- [ ] 从业务事件返回首页，阅读位置与筛选保留
- [ ] 窗口不滚动，输入框始终可见
