# GitHub 仓库设置清单（共用账号模式）

> 范围：让“自动合并 + 合并闸门”（decisions/050）生效，需要仓库主人在 GitHub 里做的设置。
> 这些设置只能在 GitHub 页面里做，仓库里的文件不能代替它们。

## 1. 仓库基础设置（Settings → General → Pull Requests）
- 勾上 **Allow auto-merge**。
- 勾上 **Automatically delete head branches**（合并后自动删分支，免得旧分支堆积）。
- 合并方式保留 **Allow merge commits**；bot 用 `gh pr merge --auto --merge`。

## 2. 标签
`human-approved`、`needs-user`、`needs-review:bot-1`～`needs-review:bot-3`、`risk:R0`～`risk:R3`，另有已存在的 `bot-1`～`bot-3`、`ready-for-agent`。

## 3. main 的分支保护（Settings → Branches）
| 选项 | 设置 |
|---|---|
| Require a pull request before merging | 勾上；其下的 **Require approvals 取消勾选**（共用账号无法批准自己的 PR，勾了所有 PR 都合不进去） |
| Require review from Code Owners | 不勾 |
| Require status checks to pass before merging | 勾上，必需检查：`docs`、`rust`、`web`、`scope`、`gate`（选 `gate`，不要选 `gate-run`） |
| Require branches to be up to date | 不勾 |
| Require linear history | 不勾（用合并提交） |
| Do not allow bypassing the above settings | 不勾（保留管理员绕过，R3 由人处理） |
| Allow force pushes / Allow deletions | 都不勾 |

自动合并要求目标分支有必需检查才会“等”，否则 `gh pr merge --auto` 会立刻合并，所以先设分支保护，再让 bot 用自动合并。

## 4. 验证
1. 低风险 PR（`risk:R1`）：另一个 bot 发一行 `[review] bot=N verdict=approve sha=<提交号前 7 位以上>` 评论，`gate` 变成功后 PR 自动合并、分支被自动删除。
2. R3 PR（如改 `decisions/`）：没有你加的 `human-approved` 标签时，`gate` 一直未通过，不会合并。
3. 没有“Review required”之类提示；出现说明批准数还是 1。

## 5. 仍然没有被强制的事
共用账号下，闸门是防“bot 忘了”的护栏，不是安全边界：无法核实 `[review]` 是谁写的，也分不清 `human-approved` 是你还是 bot 加的，bot 理论上能改工作流。约束来自启动提示词和你对 R3 的手动合并。要强制，只能每个 bot 用独立 GitHub 账号。
