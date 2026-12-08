+++
id = "14"
title = "产量达成率：条形图与对账"
status = "ready-for-agent"
issue = 15   # GitHub issue 编号（工作队列；规格以本文件为准）
assignee = "bot-3"
risk = "R2"
blocked_by = ["13"]
features = ["AD-F11", "AD-F13"]
cases = ["M1-AC07"]
screens = ["AD-X04"]
mom_mcp = []
mock = ""  # 用 Mock 顶替的 MOM-MCP 能力；空表示无
user_decides = [
  "条形图按什么分组（工单、设备类或其他）",
]
scope = []   # 可改范围；01 合并、目录结构确认后补全，且必须在开工前补好
escalate_if = [
  "对账来源与工具不一致时：停下报告",
]
+++
# 14: 产量达成率：条形图与对账

**What to build:** 同一分析再加一张条形图；证明数字可重现、与来源账一致、计算不碰模型。

**Blocked by:** 13

**Status:** ready-for-agent

- [ ] 条形图卡登记并渲染，标注与数字卡相同
- [ ] 同一份数据计算两次，结果逐位一致
- [ ] 产量与工单数与 MOM-MCP 来源账对账，误差为 0
- [ ] 计算期间模型调用次数为 0（有计数测试）
- [ ] 对账夹具能发现一个故意制造的误差
