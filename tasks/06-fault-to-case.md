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
mock = "R3"  # 故障事件源：MOM-MCP R3（偶发故障）未交付，按 M1_SCENARIOS 的 given 用登记过的 Mock 事件源顶替（登记号 fault_event），真实能力交付后由“把 Mock 换成真实”的工单替换
user_decides = [
  "案例分级的规则表（MOM_DESK 只写了含义，没有机器可判的条件）：我起草只覆盖 M1 必做场景，你确认后才合并",
]
scope = [   # 可改范围（按 01 的目录约定）；共享登记点（路由、迁移、契约、依赖、错误码）可按“只追加”改，不用列出
  "server/src/features/cases/**",
  "server/tests/cases*",
  "web/src/features/cases/**",
  "web/tests/cases*.spec.ts",
  "docs/milestones/M1_SCENARIOS.md",   # 第 4 节追加 fault_event 的 Mock 登记（验收 M1-AC11 要求登记表与代码一致，同 04 先例）
  "server/src/features/devices/mock.rs",   # 只改它的登记测试：登记表自 06 起由多特性共享，04 的“全表一致”断言在 06 加行后必然失败，改为“本特性 Mock 是登记表子集”
  "server/src/main.rs",   # 只在世界接入分支里追加一行案例引擎启动调用（装配点，同 controller 的做法）
]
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
