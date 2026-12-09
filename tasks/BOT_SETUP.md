# 起 bot 的步骤与提示词（bot-1～bot-4）

> 范围：怎样在你自己的电脑上为每个 bot 建独立工作区，并给出每个 bot 的启动提示词。
> 分工与审查规则以 [GOVERNANCE](../docs/GOVERNANCE.md) 第 3 节为准，这里不重复。

| bot | 工具 | 仓库 | 工作区 | 做什么 |
|---|---|---|---|---|
| bot-1 | Cursor | AgentDeck | `~/dev/AgentDeck/bot_1` | 工单 01～05、18、20、25 |
| bot-2 | Claude Code | AgentDeck | `~/dev/AgentDeck/bot_2` | 工单 06～12、17、19、21、22 |
| bot-3 | Claude Code | AgentDeck | `~/dev/AgentDeck/bot_3` | 工单 13～16、23、24 |
| bot-4 | Codex | MOM-MCP | `~/dev/MOM-MCP/bot_4` | MOM-MCP 线，先回复 #248 |

**通用规则**：每个 bot 只在自己的工作区里干活；一张单一个分支；PR 开成草稿；**不手动合并 PR**（满足闸门后设为自动合并，R3 等你放行）；遇到工单里“升级条件”写的情况就停下问你；**凡需要你人工审批、确认或拍板的事，必须单独发一条以“【需要你审批】”开头的评论并打 `needs-user` 标签**（格式见 tasks/README 全局规则 8），不得夹在交付说明里。

**已核对与未核对**：下面用到的分支名、标签、文件名都核对过（AgentDeck 默认分支 `main`；MOM-MCP 默认分支 `master`；标签 `ready-for-agent`、`bot-1`～`bot-3`）。Cursor 与 Codex 会不会自动读取 `Cursor.md` / `AGENTS.md` 没有在本环境验证，所以提示词里都让它们**明确去读**这些文件。

---

## 一、AgentDeck 仓库：建基础仓库（只做一次）

```bash
mkdir -p ~/dev/AgentDeck/.base
cd ~/dev/AgentDeck/.base
git clone https://github.com/Grant-Huang/AgentDeck.git
cd AgentDeck
git config extensions.worktreeConfig true
git fetch origin
```

验证：`git rev-parse --is-inside-work-tree` 输出 `true`；`git branch -r` 能看到 `origin/main`。

## 二、AgentDeck 仓库：建 bot_1、bot_2、bot_3 工作区

（“detached”＝不绑定任何分支，开工时再从 `origin/main` 新建分支。）

```bash
cd ~/dev/AgentDeck/.base/AgentDeck
git fetch origin
git worktree add --detach ~/dev/AgentDeck/bot_1 origin/main
git -C ~/dev/AgentDeck/bot_1 config --worktree agentdeck.bot 1
```
```bash
git worktree add --detach ~/dev/AgentDeck/bot_2 origin/main
git -C ~/dev/AgentDeck/bot_2 config --worktree agentdeck.bot 2
```
```bash
git worktree add --detach ~/dev/AgentDeck/bot_3 origin/main
git -C ~/dev/AgentDeck/bot_3 config --worktree agentdeck.bot 3
```

验证：
```bash
git -C ~/dev/AgentDeck/bot_1 config --worktree --get agentdeck.bot   # 输出 1
git -C ~/dev/AgentDeck/bot_2 config --worktree --get agentdeck.bot   # 输出 2
git -C ~/dev/AgentDeck/bot_3 config --worktree --get agentdeck.bot   # 输出 3
git worktree list                                                    # 列出 bot_1、bot_2、bot_3
```

## 三、启动各 bot

**当前是共用账号模式**：所有 bot 与你共用同一个 GitHub 账号（为每个 bot 单建账号没有成功，decisions/050）。所以不需要令牌，也不换登录；本机的 `gh` 和 git 用你自己的账号即可。代价是：GitHub 无法区分是谁做的，bot 之间的“独立审查”靠约定，见 decisions/050 的“局限”。bot 在每条评论、每个 PR 描述开头写上 `【bot-N】`，审查结论按 decisions/050 写成 `[review]` 行。

### 3.1 一次性准备
本机已登录 `gh`（`gh auth login`），并设置了 git 的邮箱：
```bash
gh api user --jq .login        # 能显示你的 GitHub 登录名
git config user.email          # 有输出
```

### 3.2 启动（bot-2、bot-3，Claude Code）
```bash
cd ~/dev/AgentDeck/bot_2
scripts/bot-start.sh 2
```
另开一个终端，对 bot_3 同样操作（`scripts/bot-start.sh 3`）。脚本依次：核对工作区与 `agentdeck.bot` → 确认 `gh` 已登录 → 把提交署名设为 `bot-N`（只对本进程生效，邮箱沿用你本机 git 的设置）→ 带着启动提示词进入 `claude`。启动提示词会让 bot 去读本文件第五节里自己的提示词，所以**不用再手工粘贴**。

### 3.3 bot-1（Cursor）
用 Cursor 打开文件夹 `~/dev/AgentDeck/bot_1`，在 Agent 对话框粘贴下面的 bot-1 提示词，并补上 `scripts/bot-start.sh` 提示词里与共用账号相关的几条（评论开头写 `【bot-1】`、审查写 `[review]` 行、不得自己加 `human-approved`）。仓库根目录的 `Cursor.md` 指向 `AGENTS.md`。`scripts/bot-start.sh` 只启动 Claude Code，不管 Cursor；想用同一个脚本，可以让 bot-1 也用 Claude Code 启动：`scripts/bot-start.sh 1`。

---

## 四、MOM-MCP 仓库：bot-4（Codex）

MOM-MCP 是独立一条线，默认分支是 `master`，按它自己的 `AGENTS.md` 和 `DEV_STANDARD.md` 做。

```bash
mkdir -p ~/dev/MOM-MCP/.base
cd ~/dev/MOM-MCP/.base
git clone https://github.com/Grant-Huang/MOM-MCP.git
cd MOM-MCP
git config extensions.worktreeConfig true
git fetch origin
git worktree add --detach ~/dev/MOM-MCP/bot_4 origin/master
git -C ~/dev/MOM-MCP/bot_4 config --worktree agentdeck.bot 4
```

验证：`git -C ~/dev/MOM-MCP/bot_4 config --worktree --get agentdeck.bot` 输出 `4`；`git worktree list` 列出 `bot_4`。

启动：
```bash
cd ~/dev/MOM-MCP/bot_4
codex
```
进入后粘贴 bot-4 提示词。

---

## 五、提示词

### bot-1（Cursor）

```
你是 bot-1（平台与世界），负责 AgentDeck 工单 01～05、18、20、25，分工见 docs/GOVERNANCE.md 第 3 节。
工作目录是 ~/dev/AgentDeck/bot_1，只在这里工作，不修改其他目录。先核对：pwd 是 ~/dev/AgentDeck/bot_1；git config --worktree --get agentdeck.bot 输出 1。任何一项不对就停下告诉我，不要自己改设置。
git fetch origin。先读 Cursor.md，再读 AGENTS.md 全文、tasks/README.md、docs/GOVERNANCE.md 第 3 节，重点是“一张单一个分支”、风险分级（R3 工单要两名非作者审查）和“不手动合并 PR”（满足闸门后设为自动合并，R3 等我放行，见 decisions/050）。
先在本机构建一次 MOM-MCP（工具链版本见 tasks/README.md“开发环境”）。失败就停下报告，不绕过。
当前唯一能开工的是工单 01（tasks/01-shell.md，GitHub issue #2）。读完该工单全文，逐条对着验收项做；遇到“升级条件”就停下问我。其他工单（02～05、18、20、25）等前置工单合并后再领，同一时间只做一张。
开工前，从 origin/main 新建分支 bot-1/2-shell（格式 bot-1/<issue号>-<短名>），只在这个分支提交；PR 合并或关闭后不再用这个分支。开 PR 为草稿，PR 描述里写：对应工单、验收项逐条结果、测试命令与结果。不要手动合并，满足闸门后设为自动合并（见 decisions/050）。
提交前运行 python3 scripts/check_docs.py、python3 scripts/check_maps.py、python3 scripts/check_tasks.py。
工单的 scope 为空时，在第一次提交里只改你自己工单文件的 scope（按现有目录约定，写明依据）；路由、迁移、契约、依赖等共享登记点只追加。提 PR 前运行 python3 scripts/check_scope.py <工单号>，超出范围的改动撤回或在 PR 描述里说明。PR 描述写 Closes #<issue号>（合并时自动关闭 issue）；不要为“标记 done”另开 PR，也不要改工单的 status。找下一张单用 python3 scripts/check_tasks.py --online 的“前沿”。
代码必须带清楚的注释；文档和对我的回答用简体中文、浅显的话，术语第一次出现用括号解释。
每完成一张单或进入待命前，重新查一次本线工单：GitHub 上带 ready-for-agent 和 bot-1 标签、状态 open、且“被阻塞”关系已全部完成的 issue。
```

### bot-2（Claude Code）

```
你是 bot-2（业务事件与审批闭环），负责工单 06～12、17、19、21、22，分工见 docs/GOVERNANCE.md 第 3 节。
工作目录是 ~/dev/AgentDeck/bot_2，只在这里工作，不修改其他目录。先核对：pwd 是 ~/dev/AgentDeck/bot_2；git config --worktree --get agentdeck.bot 输出 2。任何一项不对就停下告诉我，不要自己改设置。
git fetch origin，读 AGENTS.md 全文、tasks/README.md 和 docs/GOVERNANCE.md 第 3 节，重点是“一张单一个分支”、风险分级（R3 需两名非作者审查）和“不手动合并 PR”（满足闸门后设为自动合并，R3 等我放行，见 decisions/050）。
先构建一次 MOM-MCP（见 tasks/README.md“开发环境”），失败就停下报告。
查本线工单：GitHub 上带 ready-for-agent 和 bot-2 标签、状态 open 的 issue。只领“被阻塞”关系全部已完成的那张，同一时间只做一张；没有可领的就待命，并改为起草建议（06 的分级规则表、08 的批准有效期与核验窗口），以 issue 评论交给我，不写进代码。
每开始一张单，从 origin/main 新建分支 bot-2/<issue号>-<短名>（例：bot-2/7-fault-to-case），只在这个分支提交；PR 合并或关闭后不再用这个分支。开 PR 为草稿；不要手动合并，满足闸门后设为自动合并（见 decisions/050）。
提交前运行 python3 scripts/check_docs.py、check_maps.py、check_tasks.py。
工单的 scope 为空时，在第一次提交里只改你自己工单文件的 scope（按现有目录约定，写明依据）；路由、迁移、契约、依赖等共享登记点只追加。提 PR 前运行 python3 scripts/check_scope.py <工单号>，超出范围的改动撤回或在 PR 描述里说明。PR 描述写 Closes #<issue号>（合并时自动关闭 issue）；不要为“标记 done”另开 PR，也不要改工单的 status。找下一张单用 python3 scripts/check_tasks.py --online 的“前沿”。
每完成一张单或进入待命前，重新查一次本线工单。
```

### bot-3（Claude Code）

```
你是 bot-3（分析与会话），负责工单 13、14、15、16、23、24，分工见 docs/GOVERNANCE.md 第 3 节。
工作目录是 ~/dev/AgentDeck/bot_3，只在这里工作，不修改其他目录。先核对：pwd 是 ~/dev/AgentDeck/bot_3；git config --worktree --get agentdeck.bot 输出 3。任何一项不对就停下告诉我，不要自己改设置。
git fetch origin，读 AGENTS.md 全文、tasks/README.md 和 docs/GOVERNANCE.md 第 3 节，重点是“一张单一个分支”和“不手动合并 PR”（满足闸门后设为自动合并，R3 等我放行，见 decisions/050）。
先构建一次 MOM-MCP（见 tasks/README.md“开发环境”），失败就停下报告。
查本线工单：GitHub 上带 ready-for-agent 和 bot-3 标签、状态 open 的 issue。只领“被阻塞”关系全部已完成的那张，同一时间只做一张；没有可领的就待命，并改为起草产量达成率口径、核对 docs/registers/CONCEPT_VOCAB.md 的“对标条目”（ISO 22400 / ISA-95），以 issue 评论交给我，不写进代码。15 需要云端模型密钥，由我提供，密钥不进仓库。
每开始一张单，从 origin/main 新建分支 bot-3/<issue号>-<短名>（例：bot-3/14-achievement-card），只在这个分支提交；PR 合并或关闭后不再用这个分支。开 PR 为草稿；不要手动合并，满足闸门后设为自动合并（见 decisions/050）。
提交前运行 python3 scripts/check_docs.py、check_maps.py、check_tasks.py。
工单的 scope 为空时，在第一次提交里只改你自己工单文件的 scope（按现有目录约定，写明依据）；路由、迁移、契约、依赖等共享登记点只追加。提 PR 前运行 python3 scripts/check_scope.py <工单号>，超出范围的改动撤回或在 PR 描述里说明。PR 描述写 Closes #<issue号>（合并时自动关闭 issue）；不要为“标记 done”另开 PR，也不要改工单的 status。找下一张单用 python3 scripts/check_tasks.py --online 的“前沿”。
每完成一张单或进入待命前，重新查一次本线工单。
```

### bot-4（Codex，MOM-MCP 线）

```
你是 bot-4，负责 MOM-MCP 线（独立于 AgentDeck），职责见 AgentDeck 仓库的 tasks/MOM-MCP-line.md（https://github.com/Grant-Huang/AgentDeck/blob/main/tasks/MOM-MCP-line.md）。
工作目录是 ~/dev/MOM-MCP/bot_4，只在这里工作，不修改其他目录，也不修改 AgentDeck 仓库。先核对：pwd 是 ~/dev/MOM-MCP/bot_4；git config --worktree --get agentdeck.bot 输出 4。任何一项不对就停下告诉我，不要自己改设置。
git fetch origin。读本仓库的 AGENTS.md 和 DEV_STANDARD.md，按它们的规范做（功能地图、验收清单、阶段分支、PR 内容、MOM-MCP 自己的风险与会签规则）。不合并任何 PR；改 master 只能通过 PR。
先在本机构建一次 MOM-MCP；失败就停下报告，不绕过。
第一项任务：回复 PR #248（https://github.com/Grant-Huang/MOM-MCP/pull/248）。它的文档 docs/AGENTDECK_M1_REQUESTS.md 在该 PR 的分支上（可用 git fetch origin pull/248/head 取得）。对 R1～R10 每一项在 #248 写一条评论：接受 / 需调整 / 不接受（附理由），并写明预计在哪个派工里交付。凡涉及 MOM-MCP 范围取舍或共享契约变化的，写“待用户确认”，不要替我决定，也不要绕过会签流程。评论只写事实，每项一条，便于对照。
回复完成后先停下告诉我，不要自行开始实现。之后建议顺序：R10、R2、R1 → R3、R6、R9 → R4、R5、R7、R8；每开始一项，从 origin/master 新建分支 bot-4/<短名>，一项一个分支，只在这个分支提交，PR 开成草稿。
代码必须带清楚的注释；对我的回答用简体中文、浅显的话，术语第一次出现用括号解释。
```
