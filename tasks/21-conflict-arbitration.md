+++
id = "21"
title = "同一设备两个动作的冲突裁决"
status = "ready-for-agent"
issue = 24   # GitHub issue 编号（工作队列；规格以本文件为准）
assignee = "bot-2"
risk = "R3"
blocked_by = ["17", "20"]
features = ["AD-F08", "AD-F09"]
cases = ["E1"]
screens = ["AD-X03"]
mom_mcp = ["R3", "R5"]
mock = ""  # 用 Mock 顶替的 MOM-MCP 能力；空表示无
user_decides = [
]
scope = []   # 可改范围；01 合并、目录结构确认后补全，且必须在开工前补好
escalate_if = [
  "冲突类型多于“对象被占用”：停下，列给你确认",
  "冲突裁决需要自动选择方案时（设计不做）：停下",
]
+++
# 21: 同一设备两个动作的冲突裁决

**What to build:** 同一台设备既有预防维修待批又有急单要赶时，先批准一个动作，第二个动作的批准卡展示“对象被占用”的冲突；人必须选原因类别并写依据，冲突项与依据进入决策记录。

**Blocked by:** 17、20

**Status:** ready-for-agent

- [ ] 第二张批准卡展示对象被占用的冲突与双方方案
- [ ] 必须选原因类别并写依据，否则拒绝提交
- [ ] 冲突项与依据进入决策记录，与批准同一事务
- [ ] 审查：两名非作者独立审查通过（R3）
