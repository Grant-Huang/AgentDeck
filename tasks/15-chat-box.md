+++
id = "15"
title = "悬浮会话收发消息"
status = "ready-for-agent"
issue = 16   # GitHub issue 编号（工作队列；规格以本文件为准）
assignee = "bot-3"
risk = "R2"
blocked_by = ["02"]
features = ["AD-F10"]
cases = ["M1-AC10"]
screens = ["AD-X01"]
mom_mcp = []
mock = ""  # 用 Mock 顶替的 MOM-MCP 能力；空表示无
user_decides = [
  "使用哪家云端模型与密钥如何提供（密钥不得进仓库）",
]
scope = [   # 可改范围（按 01 的目录约定）；共享登记点（路由、迁移、契约、依赖、错误码）可按“只追加”改，不用列出
  "server/src/features/chat/**",
  "server/tests/chat*.rs",
  "web/src/features/chat/**",
  "web/tests/chat*.spec.ts",
  "README.md",   # 只追加：模型接口的环境变量说明
]
escalate_if = [
  "需要把仿真之外的真实工厂数据或员工信息发给云端模型时：停下（外发脱敏属 M2，decisions/013）",
  "模型密钥需要写进仓库或日志时（绝对禁止）",
]
+++
# 15: 悬浮会话收发消息

**What to build:** 右下角的悬浮框能发消息、收到云端模型的流式回答；这一张不涉及任何业务内容。

**Blocked by:** 02

**Status:** ready-for-agent

- [ ] 悬浮框位于固定位置，窗口不滚动，输入框始终可见
- [ ] 流式回答；流式失败退回非流式；模型出错如实显示统一错误码
- [ ] 会话与消息保存，刷新后仍在
- [ ] 发送内容只含用户输入，不夹带业务数据
- [ ] 密钥通过环境提供，不出现在仓库、日志、响应中（有测试扫描）
