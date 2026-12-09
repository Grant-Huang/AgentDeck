+++
id = "11"
title = "改派到别的机床"
status = "ready-for-agent"
issue = 12   # GitHub issue 编号（工作队列；规格以本文件为准）
assignee = "bot-2"
risk = "R3"
blocked_by = ["10"]
features = ["AD-F05", "AD-F07"]
cases = ["M1-AC05", "M1-AC02", "A2"]
screens = ["AD-X02"]
mom_mcp = ["R3"]
mock = ""  # 用 Mock 顶替的 MOM-MCP 能力；空表示无
user_decides = [
]
scope = []   # 可改范围；01 合并、目录结构确认后补全，且必须在开工前补好
escalate_if = [
  "目标机床的“能加工”判定条件不明确时：停下请你定",
]
+++
# 11: 改派到别的机床

**What to build:** 故障业务事件多一个候选方案：把工序改派到别的机床；批准后，回读确认工序出现在新机床的队列里。

**Blocked by:** 10

**Status:** ready-for-agent

- [ ] 候选集新增“改派”，前提是目标机床可用且能加工，由程序判定
- [ ] 批准后回读工序在新队列
- [ ] 目标机床变得不可用时，按 10 的规则作废并展示差异
- [ ] 同场景同种子，改派与不改派的准时交付率可比较（方向，不设阈值，见 OPEN_ISSUES D7）
