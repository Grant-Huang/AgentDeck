+++
id = "06"
title = "故障变成案例"
status = "ready-for-agent"
issue = 7   # GitHub issue 编号（工作队列；规格以本文件为准）
assignee = "bot-2"
risk = "R2"
blocked_by = ["04"]
features = ["AD-F04"]
cases = ["M1-AC01", "M1-AC09"]
screens = ["AD-X01"]
mom_mcp = ["R3"]
mock = ""  # 用 Mock 顶替的 MOM-MCP 能力；空表示无
user_decides = [
  "案例分级的规则表（MOM_DESK 只写了含义，没有机器可判的条件）：我起草只覆盖 M1 必做场景，你确认后才合并",
]
scope = []   # 可改范围；01 合并、目录结构确认后补全，且必须在开工前补好
escalate_if = [
  "分级规则表未经你确认前不得合并",
  "案例合并或去重（OPEN_ISSUES D1）：不做",
  "需要写批准、执行相关表时（后续工单）",
]
+++
# 06: 故障变成案例

**What to build:** 在仿真里让一台机床故障，首页“为你关注”和案例看板里出现一个带级别的案例，排序按级别、再按剩余时限。

**Blocked by:** 04

**Status:** ready-for-agent

- [ ] 事件由程序按规则分级，模型不能降级
- [ ] 同一事件只建一个案例
- [ ] 案例出现在“为你关注”和案例看板，排序：级别优先，同级剩余时限升序
- [ ] 案例记录“发生”时间；超时案例标红，不自动决定
- [ ] 引擎每虚拟分钟处理耗时有度量输出
- [ ] 分级规则表以草案形式列在 PR 中等你确认
