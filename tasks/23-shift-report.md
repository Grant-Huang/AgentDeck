+++
id = "23"
title = "班次交接报告"
status = "ready-for-agent"
issue = 26   # GitHub issue 编号（工作队列；规格以本文件为准）
assignee = "bot-3"
risk = "R2"
blocked_by = ["14", "15"]
features = ["AD-F14"]
cases = ["F1"]
screens = ["AD-X06"]
mom_mcp = ["R1"]
mock = "趋势读取（R1 未交付前）"  # 用 Mock 顶替的 MOM-MCP 能力；空表示无
user_decides = [
  "班次报告的固定模板里含哪些章节与口径",
]
scope = []   # 可改范围；01 合并、目录结构确认后补全，且必须在开工前补好
escalate_if = [
  "让模型生成或修改任何数字时（绝对禁止）",
  "遗留事项的来源不明时：停下报告",
]
+++
# 23: 班次交接报告

**What to build:** 一个班次结束后，打开班次报告：按固定模板含达成、停机、质量、遗留事项、交接；数字来自分析代码，AI 只写摘要。

**Blocked by:** 14、15

**Status:** ready-for-agent

- [ ] 按固定模板输出达成、停机、质量、遗留事项、交接
- [ ] 数字全部来自分析代码，带口径版本，模型不填数字
- [ ] 遗留事项与来源的交接清单一致
- [ ] 同一班次同一种子重复生成，数字一致
