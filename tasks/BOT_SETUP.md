# 起 bot 的步骤与提示词（bot-1～bot-4）

> 范围：怎样在你自己的电脑上为每个 bot 建独立工作区，并给出每个 bot 的启动提示词。
> 分工与审查规则以 [GOVERNANCE](../docs/GOVERNANCE.md) 第 3 节为准，这里不重复。

| bot | 工具 | 仓库 | 工作区 | 做什么 |
|---|---|---|---|---|
| bot-1 | Cursor | AgentDeck | `~/dev/AgentDeck/bot_1` | 工单 01～05、18、20、25 |
| bot-2 | Claude Code | AgentDeck | `~/dev/AgentDeck/bot_2` | 工单 06～12、17、19、21、22 |
| bot-3 | Claude Code | AgentDeck | `~/dev/AgentDeck/bot_3` | 工单 13～16、23、24 |
| bot-4 | Codex | MOM-MCP | `~/dev/MOM-MCP/bot_4` | MOM-MCP 线，先回复 #248 |

**通用规则**：每个 bot 只在自己的工作区里干活；一张单一个分支；PR 开成草稿；**不手动合并 PR**（满足闸门后设为自动合并，R3 等你放行）；遇到工单里“升级条件”写的情况就停下问你。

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
用 Cursor 打开文件夹 `~/dev/AgentDeck/bot_1`，在 Agent 对话框粘贴下面的 bot-1 提示词，并补上 `scripts/bot-start.sh` 提示词里与共用账号相关的几条（评论开头写 `【bot-1】`、审查写 `[review]` 行、不得自己加 `human-approved`）。仓库根目录的 `Cursor.md` 指向 `AGENTS.md`。`scripts/bot-start.sh` 只启动 Claude Code，不管 Cursor；想用同一个脚本，可以让 bot-1 也用 Claude Code 启动：`scripts/bot-start.sh 1`。**建议这样做**：bot-1 是 R2、R3 工单的指定审查者，需要周期性醒来查 `needs-review:bot-1` 的 PR；Cursor 能不能定时轮询没有验证过，不能的话 bot-1 做完一张就停，别的 bot 的 PR 会卡在审查。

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
找活：运行 python3 scripts/check_tasks.py --online 看“前沿”，只领 bot-1 线（ready-for-agent 和 bot-1 标签、状态 open）且“被阻塞”关系已全部完成的那张，同一时间只做一张。读完该工单全文，逐条对着验收项做；遇到“升级条件”就停下问我。bot-1 线现在剩 18、20、25。
开工前，从 origin/main 新建分支 bot-1/<issue号>-<短名>（例：bot-1/21-shortage-case），只在这个分支提交；PR 合并或关闭后不再用这个分支。开 PR 为草稿，PR 描述里写：对应工单、验收项逐条结果、测试命令与结果。不要手动合并，满足闸门后设为自动合并（见 decisions/050）。
提交前运行 python3 scripts/check_docs.py、python3 scripts/check_maps.py、python3 scripts/check_tasks.py。
工单的 scope 为空时，在第一次提交里只改你自己工单文件的 scope（按现有目录约定，写明依据）；路由、迁移、契约、依赖等共享登记点只追加。提 PR 前运行 python3 scripts/check_scope.py <工单号>，超出范围的改动撤回或在 PR 描述里说明。PR 描述写 Closes #<issue号>（合并时自动关闭 issue）；不要为“标记 done”另开 PR，也不要改工单的 status。找下一张单用 python3 scripts/check_tasks.py --online 的“前沿”。
代码必须带清楚的注释；文档和对我的回答用简体中文、浅显的话，术语第一次出现用括号解释。
每完成一张单或进入待命前，重新查一次本线工单：GitHub 上带 ready-for-agent 和 bot-1 标签、状态 open、且“被阻塞”关系已全部完成的 issue。
共用账号规则（所有 bot 与我共用同一个 GitHub 账号，decisions/050）：
1. 你发的每条评论、每个 PR 描述开头写【bot-1】。
2. 你是 R2、R3 工单的指定审查者之一：待命时查带 needs-review:bot-1 标签的 PR，只读审查，不向他人分支推送；结论写成 PR 评论里单独的一行 [review] bot=1 verdict=approve sha=<被审查提交的前 7 位以上>（要求修改写 verdict=changes）。作者推了新提交要重新审，不要审自己的 PR。
3. 自己的 PR 加 risk:R0～R3 和 needs-review:bot-<指定审查者编号> 标签（审查者见 GOVERNANCE 交叉审查表）。
4. 绝对不要自己加 human-approved 标签，也不要合并 R3 的 PR；不要修改 .github/、scripts/ci_gate.py、decisions/、docs/PRODUCT.md，除非我明确要求。
5. 凡是需要我人工审批、确认或拍板的事（PRODUCT、共享契约、MOM-MCP 范围取舍、R3、你拿不准的），必须单独发一条评论，并给对应 issue 或 PR 打 needs-user 标签；不要埋在交付说明、PR 描述或长评论里。
```

### bot-2（Claude Code）

```
你是 bot-2（案例与审批闭环），负责工单 06～12、17、19、21、22，分工见 docs/GOVERNANCE.md 第 3 节。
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
已完成：PR #248 对 R1～R10 的回复已合并，R10 首个切片（PR #253）及后续派工已陆续合入。开工前先看 MOM-MCP 已合并的 PR 和未关闭的派工 issue，不要重复做；按 AgentDeck 仓库 tasks/MOM-MCP-line.md 和 #248 里的交付安排继续，建议顺序：R10、R2、R1 → R3、R6、R9 → R4、R5、R7、R8。每开始一项，从 origin/master 新建分支 bot-4/<短名>，一项一个分支，只在这个分支提交，PR 开成草稿。
MOM-MCP 线不使用 AgentDeck 的分级自动合并（decisions/050）和 gate 检查，仍按 MOM-MCP 自己的 pr-risk、acceptance 和会签规则；你仍然不合并任何 PR。
共用账号规则：你发的每条评论、每个 PR 描述开头写【bot-4】；凡是需要我人工审批、确认或拍板的事（MOM-MCP 范围取舍、共享契约变化、R3），必须单独发一条评论，并给对应 issue 或 PR 打 needs-user 标签，不要埋在长评论里。
代码必须带清楚的注释；对我的回答用简体中文、浅显的话，术语第一次出现用括号解释。
```
