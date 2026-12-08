+++
id = "02"
title = "口令登录"
status = "ready-for-agent"
issue = 3   # GitHub issue 编号（工作队列；规格以本文件为准）
assignee = "bot-1"
risk = "R3"
blocked_by = ["01"]
features = ["AD-F01"]
cases = ["M1-AC04"]
screens = []
mom_mcp = []
mock = ""  # 用 Mock 顶替的 MOM-MCP 能力；空表示无
user_decides = [
  "口令首次从哪里设置（首次启动时设置，还是配置文件）——设计里没写",
]
scope = [   # 可改范围（按 01 的目录约定）；共享登记点（路由、迁移、契约、依赖、错误码）可按“只追加”改，不用列出
  "server/src/features/auth/**",
  "server/tests/auth*.rs",
  "web/src/features/auth/**",
  "web/tests/auth*.spec.ts",
]
escalate_if = [
  "需要保存口令明文，或把口令、凭证放进日志、Agent 环境、工作目录时（绝对禁止，须停下）",
  "真实登录与生产身份映射（另行设计，不在 M1）",
  "多人授权（已冻结）",
]
+++
# 02: 口令登录

**What to build:** 用户在浏览器输入口令进入桌面；没登录就访问受保护的页面或接口，会被拒绝。这是“只有人能批准”的第一块基石。

**Blocked by:** 01

**Status:** ready-for-agent

- [ ] 正确口令登录后进入桌面，错误口令被拒
- [ ] 登录凭证是 HttpOnly、SameSite=Strict 的 cookie，并校验 Origin；服务端只存口令哈希
- [ ] 未登录访问受保护页面或接口被拒绝并留痕
- [ ] 本机 HTTP 的 Host 只允许 localhost、127.0.0.1、[::1] 且端口匹配，其余返回 403 与 E_HTTP_HOST，不信任转发头
- [ ] 口令与凭证不出现在日志、响应或 Agent 环境里（有测试扫描）
- [ ] 审查：由另一个 bot 独立审查通过（R3）
