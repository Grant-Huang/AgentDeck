#!/usr/bin/env bash
# 以指定 bot 的 GitHub 身份启动 Claude Code。用法：  scripts/bot-start.sh 2      # 启动 bot-2
# 做的事：① 读该 bot 的令牌并只在本进程里生效；② 核对工作区；③ 核对 GitHub 身份确实是 grant-huang-bot-N，
#         不是就拒绝启动（防止悄悄回落到你自己的账号）；④ 设好提交署名与推送凭证；⑤ 带着启动提示词进入 claude。
set -euo pipefail

N="${1:?用法：$0 <bot 编号，例如 2>}"
[[ "$N" =~ ^[1-3]$ ]] || { echo "只支持 bot-1～bot-3（bot-4 在 MOM-MCP 仓库，另行启动）" >&2; exit 1; }

BOT_LOGIN="grant-huang-bot-$N"                       # 你为 bot 建的 GitHub 账号
TOKEN_FILE="$HOME/.config/agentdeck/bot-$N.token"    # 令牌文件：放仓库之外，权限 600
WORKTREE="$HOME/dev/AgentDeck/bot_$N"
die() { echo "失败：$*" >&2; exit 1; }

# ① 令牌：只导出到本进程及其子进程（claude 和它运行的命令），不写任何全局配置
[ -f "$TOKEN_FILE" ] || die "找不到令牌文件 $TOKEN_FILE"
[ "$(stat -c %a "$TOKEN_FILE" 2>/dev/null || stat -f %Lp "$TOKEN_FILE")" = "600" ] || die "令牌文件权限必须是 600：chmod 600 $TOKEN_FILE"
export GH_TOKEN="$(cat "$TOKEN_FILE")"
unset GITHUB_TOKEN                                   # 避免别的环境变量盖过 GH_TOKEN

# ② 工作区核对（和 BOT_SETUP.md 里提示词的核对一致）
[ -d "$WORKTREE" ] || die "工作区不存在：$WORKTREE"
cd "$WORKTREE"
[ "$(git config --worktree --get agentdeck.bot || true)" = "$N" ] || die "agentdeck.bot 不是 $N，工作区不对"

# ③ 身份核对：令牌对应的账号必须是 grant-huang-bot-N
ACTUAL="$(gh api user --jq .login 2>/dev/null || true)"
[ "$ACTUAL" = "$BOT_LOGIN" ] || die "GitHub 身份是「${ACTUAL:-无法获取}」，应为 $BOT_LOGIN。拒绝启动"
ID="$(gh api user --jq .id)"

# ④ 提交署名（用环境变量，只对本进程生效）；推送凭证只用 gh 的令牌
export GIT_AUTHOR_NAME="$BOT_LOGIN"  GIT_COMMITTER_NAME="$BOT_LOGIN"
export GIT_AUTHOR_EMAIL="$ID+$BOT_LOGIN@users.noreply.github.com"  GIT_COMMITTER_EMAIL="$GIT_AUTHOR_EMAIL"
# 先清空已有的凭证助手（例如 macOS 钥匙串里缓存的你自己的账号），再只留 gh；否则 git 可能先用你自己的凭证推送
export GIT_CONFIG_COUNT=2
export GIT_CONFIG_KEY_0=credential.helper GIT_CONFIG_VALUE_0=""
export GIT_CONFIG_KEY_1=credential.helper GIT_CONFIG_VALUE_1='!gh auth git-credential'

echo "已就绪：bot-$N，GitHub 身份 $ACTUAL，工作区 $PWD"

# ⑤ 启动提示词（角色与分工见 docs/GOVERNANCE.md 第 3 节）
PROMPT="你是 bot-$N，GitHub 账号 $BOT_LOGIN。启动脚本已核对：工作区 $PWD，agentdeck.bot=$N，gh 身份=$ACTUAL。
先读 AGENTS.md、tasks/README.md、docs/GOVERNANCE.md 第 3 节、decisions/2026-12-08-050-tiered-autonomy.md，再读 tasks/BOT_SETUP.md 里 bot-$N 的提示词，按它的职责和分支、PR、检查规则工作。
本次启动与 BOT_SETUP 提示词的差异以这里为准：
1. 不再“不合并 PR”：满足闸门后用 gh pr merge --auto --merge 设为自动合并；R3 须等我加 human-approved 标签，你不要自己加任何标签放行。
2. 每次开工、每完成一张单、以及待命期间，循环做三件事：a) python3 scripts/check_tasks.py --online 看前沿并领本线工单；b) 查带 needs-review:bot-$N 标签的 PR 并只读审查（批准或要求修改，不向他人分支推送）；c) 处理自己 PR 上被要求修改的评论。
3. 自己的 PR 要审查时，加 needs-review:bot-<指定审查者编号> 标签（审查者见 GOVERNANCE 交叉审查表）；加 risk:R0～R3 标签说明风险。
4. 凡是需要我决定的事（PRODUCT、共享契约、MOM-MCP 范围取舍、R3、你拿不准的），在对应 issue 加 needs-user 标签并在会话里告诉我，不要自行决定。
5. 每次提交与推送前，先运行 gh api user --jq .login 确认是 $BOT_LOGIN；不是就立刻停下告诉我。"

exec claude "$PROMPT"
