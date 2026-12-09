+++
id = "04"
title = "看见 24 台设备"
status = "ready-for-agent"
issue = 5   # GitHub issue 编号（工作队列；规格以本文件为准）
assignee = "bot-1"
risk = "R1"
blocked_by = ["03"]
features = ["AD-F03", "AD-F18"]
cases = ["M1-AC10", "M1-AC11"]
screens = ["AD-X01"]
mom_mcp = ["R2"]
mock = "设备状态在 MOM-MCP 的 #760 交付前用登记过的 Mock 顶替；设备清单读真实"  # 用 Mock 顶替的 MOM-MCP 能力；空表示无
user_decides = [
]
scope = [   # 可改范围（按 01 的目录约定）；共享登记点（路由、迁移、契约、依赖、错误码）可按“只追加”改，不用列出
  "server/src/features/devices/**",
  "server/tests/devices*",
  "web/src/features/devices/**",
  "web/tests/devices*.spec.ts",
  "docs/milestones/M1_SCENARIOS.md",   # 第 4 节追加“Mock 登记”表（验收 M1-AC11 要求登记表与代码一致）
  "server/src/features/world/mod.rs",   # 只把 read_clock 改为 pub，让设备矩阵复用 03 的“来源是否可用”判断
]
escalate_if = [
  "设备清单也读不到真实数据时：记录并请你协调",
]
+++
# 04: 看见 24 台设备

**What to build:** 首页厂况栏出现一张设备矩阵：24 台设备按机型分组，每台按状态着色。设备清单来自真实读数，状态暂用 Mock，并明确标出。

**Blocked by:** 03

**Status:** ready-for-agent

- [ ] 24 台设备按机型分组显示，状态按 8 种状态着色
- [ ] 空、加载中、数据源不可用三种状态都有明确画面
- [ ] 窗口本身不滚动；输入框占位始终可见
- [ ] Mock 顶替的能力在登记表里逐项登记并对应 MOM-MCP 需求编号；清单与代码不一致则测试失败
- [ ] 来源不可用时的表现与 03 一致
