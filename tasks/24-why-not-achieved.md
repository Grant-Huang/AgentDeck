+++
id = "24"
title = "会话回答“今天为什么没达成”"
status = "ready-for-agent"
issue = 27   # GitHub issue 编号（工作队列；规格以本文件为准）
assignee = "bot-3"
risk = "R2"
blocked_by = ["14", "15"]
features = ["AD-F10", "AD-F11", "AD-F12", "AD-F13"]
cases = ["G1"]
screens = ["AD-X04"]
mom_mcp = ["R1", "R2"]
mock = "趋势与设备状态区间读取（R1、R2 未交付前）"  # 用 Mock 顶替的 MOM-MCP 能力；空表示无
user_decides = [
]
scope = []   # 可改范围；01 合并、目录结构确认后补全，且必须在开工前补好
escalate_if = [
  "需要新增图表能力卡时：列给你确认",
  "口径或排行规则不明时：停下，不自行定义",
]
+++
# 24: 会话回答“今天为什么没达成”

**What to build:** 在会话里问“今天为什么没达成？”，回答含达成率、停机排行、瓶颈及证据；图只使用已登记的图表能力卡，数字来自分析代码。

**Blocked by:** 14、15

**Status:** ready-for-agent

- [ ] 回答含达成率、停机排行、瓶颈与证据
- [ ] 图只使用已登记的图表能力卡，图中数字来自分析代码
- [ ] 每个数字带口径版本，区分事实与推断
- [ ] 模型只能指定画哪种图、用哪个数据
