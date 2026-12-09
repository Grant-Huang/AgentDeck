+++
id = "05"
title = "后台控制命令"
status = "ready-for-agent"
issue = 6   # GitHub issue 编号（工作队列；规格以本文件为准）
assignee = "bot-1"
risk = "R3"
blocked_by = ["03"]
features = ["AD-F16"]
cases = ["M1-AC04"]
screens = []
mom_mcp = ["R10"]
mock = ""  # 用 Mock 顶替的 MOM-MCP 能力；空表示无
user_decides = [
]
scope = [   # 可改范围（按 01 的目录约定）；共享登记点（路由、迁移、契约、依赖、错误码）可按“只追加”改，不用列出
  "server/src/features/control/**",
  "server/src/bin/**",                  # 后台命令行程序 agentdeck-ctl（不进桌面、不走 HTTP）
  "server/tests/control*",
  "server/tests/world_fake_mom.py",     # 03 的测试替身：补上受信通道的 advance_to（含“只接受下一分钟”）和共享状态目录
  "web/tests/control*.spec.ts",
  "server/src/features/world/**",       # 03 的世界状态：需要能换绑运行、调速比例随命令变化（受信通道留给控制器持有）
  "server/src/main.rs",                 # 启动时接入控制器与本机管理套接字
  "scripts/world/**",
  "Makefile",
  "README.md",
]
escalate_if = [
  "MOM-MCP 的受信控制通道调用方式不明确时：停下，由你协调",
  "后台命令需要联网时",
]
+++
# 05: 后台控制命令

**What to build:** 管理员在本机用命令行选场景、启动、停止、调速、重置仿真世界；每个命令都要输入与桌面登录相同的口令；桌面首页的时钟随之变化。桌面本身没有任何控制入口。

**Blocked by:** 03

**Status:** ready-for-agent

- [ ] 选场景、启停、调速、重置四类命令可用
- [ ] 不输入口令或口令错误，命令被拒绝并留痕
- [ ] Agent 工具面调用这些命令被拒绝
- [ ] 调速前确认，列出待批准的卡片及其剩余有效期（此时可能为空）
- [ ] 重置须再次确认
- [ ] 首页时钟随命令变化，且仍只读
