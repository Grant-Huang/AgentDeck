#!/usr/bin/env bash
# 启动 Claude Code 扮演指定 bot。用法：  scripts/bot-start.sh 2      # 启动 bot-2
# 当前是“共用账号模式”：所有 bot 与你共用同一个 GitHub 账号（decisions/050），不换令牌、不换登录。
# 脚本做的事：① 核对工作区；② 确认本机已登录 gh；③ 提交署名写成“bot-N”，方便从提交记录分清是哪个 bot；
#            ④ 带着启动提示词进入 claude。
# 以后如果改回“每个 bot 独立账号”（mode=separate），需要在这里加回令牌与身份核对，见 git 历史。
set -euo pipefail

N="${1:?用法：$0 <bot 编号，例如 2>}"
[[ "${N}" =~ ^[1-3]$ ]] || { echo "只支持 bot-1～bot-3（bot-4 在 MOM-MCP 仓库，另行启动）" >&2; exit 1; }

WORKTREE="${HOME}/dev/AgentDeck/bot_${N}"
die() { echo "失败：$*" >&2; exit 1; }

# ① 工作区核对（和 BOT_SETUP.md 里提示词的核对一致）
[ -d "${WORKTREE}" ] || die "工作区不存在：${WORKTREE}"
cd "${WORKTREE}"
[ "$(git config --worktree --get agentdeck.bot || true)" = "${N}" ] || die "agentdeck.bot 不是 ${N}，工作区不对"

# ② 本机 gh 必须已登录（共用账号；PR、评论、标签都走它）
LOGIN="$(gh api user --jq .login 2>/dev/null || true)"
[ -n "${LOGIN}" ] || die "gh 没有登录，请先运行 gh auth login"

# ③ 提交署名：名字写成 bot-N，邮箱沿用你本机 git 的设置（只对本进程生效，不改任何配置文件）
EMAIL="$(git config user.email || true)"
[ -n "${EMAIL}" ] || die "本机 git 没有设置 user.email"
export GIT_AUTHOR_NAME="bot-${N}"  GIT_COMMITTER_NAME="bot-${N}"
export GIT_AUTHOR_EMAIL="${EMAIL}" GIT_COMMITTER_EMAIL="${EMAIL}"

echo "已就绪：bot-${N}，GitHub 账号 ${LOGIN}（共用），工作区 ${PWD}"

# ④ 启动提示词（角色与分工见 docs/GOVERNANCE.md 第 3 节）
PROMPT="你是 bot-${N}。所有 bot 与我共用同一个 GitHub 账号 ${LOGIN}，所以你发的每条评论、每个 PR 描述开头都要写上【bot-${N}】，免得分不清是谁。启动脚本已核对：工作区 ${PWD}，agentdeck.bot=${N}。
先读 AGENTS.md、tasks/README.md、docs/GOVERNANCE.md 第 3 节、decisions/2026-12-08-050-tiered-autonomy.md，再读 tasks/BOT_SETUP.md 里 bot-${N} 的提示词，按它的职责和分支、PR、检查规则工作。
本次启动与 BOT_SETUP 提示词的差异以这里为准：
1. 不再“不合并 PR”：满足闸门后用 gh pr merge --auto --merge 设为自动合并。R3 要等我放行：你绝对不要自己加 human-approved 标签，也不要合并 R3 的 PR。
2. 每次开工、每完成一张单、以及待命期间，循环做三件事：a) python3 scripts/check_tasks.py --online 看前沿并领本线工单；b) 查带 needs-review:bot-${N} 标签的 PR 并只读审查，不向他人分支推送；c) 处理自己 PR 上被要求修改的评论。
3. 审查结论必须写成 PR 评论里单独的一行（共用账号无法用 GitHub 自带的“批准”）：
   [review] bot=${N} verdict=approve sha=<被审查提交的前 7 位以上>
   要求修改就写 verdict=changes。sha 必须是当前最新提交，作者推了新提交后要重新审。不要审自己的 PR。
4. 自己的 PR 要审查时，加 needs-review:bot-<指定审查者编号> 标签（审查者见 GOVERNANCE 交叉审查表）；加 risk:R0～R3 标签说明风险。
5. 凡是需要我决定的事（PRODUCT、共享契约、MOM-MCP 范围取舍、R3、你拿不准的），在对应 issue 加 needs-user 标签并在会话里告诉我，不要自行决定。
6. 不要修改 .github/、scripts/ci_gate.py、decisions/ 和 docs/PRODUCT.md，除非我明确要求；这些改动按 R3 处理。"

exec claude "${PROMPT}"
