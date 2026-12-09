# 2026-12-08-050 按风险分级放权：自动合并、代签与升级（草案，待你确认）

- 来源：草案。你在会话里认可“按分级放权”的方向，并要求起草 CI 与决策；**具体条款你尚未逐条确认，本文件在你批准并合并本 PR 之前不生效**
- 修改条款：GOVERNANCE L6 与第 3 节交叉审查说明、tasks/README 全局规则 4、tasks/BOT_SETUP 通用规则
- 关系：调整决策 042、044 中“Agent 只提 PR，批准与合并只由你做”；不改变 R3 的人工批准；与 PRODUCT 里“人的批准不可由 Agent 代替”无关（那条说的是业务里的审批卡，不是代码合并）

## 内容

### 1. 合并按风险分级
| 风险 | 合并条件 | 谁合并 |
|---|---|---|
| R0、R1 | 必需检查全绿 + 至少 1 名非作者批准 | GitHub 自动合并 |
| R2 | 必需检查全绿 + GOVERNANCE 交叉审查表指定的审查者批准 | GitHub 自动合并 |
| R3 | 必需检查全绿 + 两名指定的非作者批准 + **你加 `human-approved` 标签** | 你放行后自动合并 |

- 风险取最高者：工单文件里的 `risk`、PR 标签 `risk:R0`～`risk:R3`、改动路径的下限。既无工单风险也无标签的 PR，等级不明，按 R3。
- 路径下限：改 `docs/PRODUCT.md`、`decisions/`、`docs/GOVERNANCE.md`、`.github/`、闸门脚本、协作规则文件 → R3；改 `contracts/`、错误码登记、数据库迁移 → 至少 R2。
- 批准只认“针对最新提交”的批准：作者推了新提交，旧批准自动失效；每个审查者只看最新一条审查。
- bot 不手动合并：满足条件后由 bot 把 PR 设为自动合并，是否能合由必需检查与闸门决定，不由 bot 自己判断。

### 2. 闸门与 CI（本 PR 附带的实现）
- `.github/workflows/ci.yml`：任务 `docs`（三项文档检查与闸门单元测试）、`rust`、`web`、`scope`（按分支名找工单后跑 `check_scope.py`）。
- `.github/workflows/gate.yml` + `scripts/ci_gate.py`：按上表算出“能不能合”，把结果写成提交状态 `gate`。闸门用 `pull_request` 触发，脚本从基线分支检出、只读取 PR 信息。
- `.github/bot-accounts.json`：运行模式、bot 编号与 GitHub 账号的映射、你的账号名单。两种模式：
  - **共用账号模式（`"mode": "shared"`，当前）**：所有 bot 与你共用 `Grant-Huang` 一个账号（bot 独立账号创建失败，2026-12-09）。GitHub 不允许账号批准自己的 PR，所以**批准改为“审查结论行”**：审查者 bot 在 PR 里单独一行发 `[review] bot=N verdict=approve sha=<提交号前 7 位以上>`（要求修改写 `verdict=changes`）。闸门只认针对最新提交的最新一条；作者从分支名 `bot-N/…` 判断，作者自己的不算；R2 按交叉审查表找指定审查者，R3 要另外两名都批准。
  - **独立账号模式（以后）**：每个 bot 有自己的 GitHub 账号，改回 `"mode": "separate"` 并填 `bots` 映射，闸门改认 GitHub 的真实批准。映射为空时只核对“非作者”，**不核对“指定审查者”**，并在输出里明说。

### 3. 会签分自动与升级
- **bot-0 可代签**：同时满足 ① 不改 PRODUCT、不改共享契约（接口、错误码格式）；② 不涉及 MOM-MCP 范围的取舍；③ 不是 R3 事项；④ 取保守值，且与你已确认的决策一致。代签要在回复里写明“bot-0 代用户确认，用户可随时推翻”，落进 decisions/ 时来源如实写“bot-0 代签”。
- **必须升级给你**：除上面之外的全部。做法：issue 打 `needs-user` 标签并在会话里提醒你，等你回复。
- 你可以随时推翻任何一次代签；被推翻的事项按你的决定改，不追究 bot。

### 4. 让流转持续的约定
- 每个 bot 的会话保持一个循环，周期性做三件事：领前沿工单（`check_tasks.py --online`）；审查 `needs-review:bot-N` 标签的 PR；处理自己 PR 上被要求修改的评论。
- 需要审查时，作者给 PR 加 `needs-review:bot-N` 标签（N 是指定审查者）；审查者只读审查，把结论写成上面的 `[review]` 行（单独一行的 PR 评论；闸门监听含 `[review]` 的评论并重算），不向他人分支推送。每条评论开头写上自己是哪个 bot，免得共用账号时分不清。
- 阻塞超过一个周期仍无进展，bot 在 issue 打 `needs-user` 并说明卡在哪里。

## 前提（须你在 GitHub 里完成，我无法替你验证）
**共用账号模式（当前）**
1. 仓库设置里开启“允许自动合并”。
2. 给 `main` 设分支保护：必需检查勾选 `docs`、`rust`、`web`、`scope`、`gate`；要求 PR 合并；禁止直接推送。**不要勾“要求批准”和“必需代码所有者审查”**：同一个账号无法批准自己的 PR，勾了会让所有 PR 都合不进去。
3. 建标签：`human-approved`、`needs-user`、`needs-review:bot-1`～`needs-review:bot-3`、`risk:R0`～`risk:R3`。
4. 在你完成 1、2 之前，闸门和 CI 只能提示，不能强制；此时合并仍由你手动点。

**独立账号模式（以后，如果建好了 bot 账号）**
1. 为 bot-1～bot-3 各建独立 GitHub 账号（或 GitHub App），令牌只给本仓库所需权限，加为协作者，把登录名填进 `.github/bot-accounts.json`，并把 `mode` 改成 `separate`。
2. 分支保护再加：至少 1 个批准、有新提交时撤销旧批准。
3. 可加 `.github/CODEOWNERS`（`.github/`、闸门脚本、决策与治理文档只由你审）并勾“必需代码所有者审查”，让 bot 改不动工作流和闸门。

## 局限（如实）
- 闸门最初用 `pull_request_target` 触发，实测每次都启动即失败（原因 GitHub 没给出，Actions 日志接口也读不到），改用 `pull_request` 后实测正常：草稿、批准不足、R3 缺人工标签都被正确拦下，并写出提交状态 `gate`。
- **共用账号模式下，闸门只是防“bot 忘了”的护栏，不是安全边界**：所有 bot 与你是同一个 GitHub 账号，闸门无法核实 `[review]` 行是不是真由那个审查 bot 写的，也无法区分 `human-approved` 标签是你还是 bot 加的；工作流文件和闸门脚本理论上也都能被 bot 改。约束只来自提示词（bot 不得自己加 `human-approved`、不得自审、不得改 `.github/`），以及你对 R3 的手动合并。要强制，只能换成独立账号模式。
- 浏览器冒烟测试（`make smoke`）没放进 CI，等确认云端 runner 能跑浏览器后再加。
- 各 bot 能否持续醒着循环取决于工具：Claude Code 可用 `/loop` 或定时任务；Cursor 是否能定时轮询未验证。

## 验证记录（2026-12-09，共用账号模式，真实 GitHub）
- 闸门 `gate`（提交状态）在 PR 上正确写出：草稿、有效审查不足、R3 缺 `human-approved` 都被拦下；审查结论取自 `[review]` 评论，针对最新提交，新提交后旧审查失效，发 `[review]` 评论会自动重算。
- 分支保护：`main` 的必需检查为 `docs`、`rust`、`web`、`scope`、`gate`（`enforcement_level=everyone`），批准数不要求；设置保存前读到的是空列表，保存后 PR 的合并状态由 `unstable` 变为 `blocked`。
- 低风险端到端（PR #53，R1）：启用自动合并后仍等待；发 `[review]` 评论、`gate` 变成功后自动合并，分支被自动删除。
- 尚未端到端验证的：R3 在加 `human-approved` 标签后自动合并；bot 在你本机按启动脚本真实运行。
