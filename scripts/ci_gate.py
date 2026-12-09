#!/usr/bin/env python3
"""合并闸门：按风险等级核对一个 PR 是否“可以合并”（草案，对应 decisions/050）。

用法（在 GitHub Actions 里由 .github/workflows/gate.yml 调用，需要环境变量 GH_TOKEN、REPO、PR_NUMBER）：
    python3 scripts/ci_gate.py
本地只跑单元测试：python3 scripts/test_ci_gate.py

设计原则：
1. 本脚本只通过 GitHub API 读取 PR 的信息，**不运行 PR 里的任何代码**；工作流从基线分支（main）检出本脚本，
   这样 PR 作者改不了闸门自己。
2. 风险等级取“最高者”：工单文件里的 risk、PR 标签 risk:R0～R3、改动路径触发的下限。等级不明按 R3（GOVERNANCE §4）。
3. 闸门只判断“满足条件与否”，不合并；合并由 GitHub 的“自动合并”在必需检查全绿后执行。
"""
import glob, json, os, re, subprocess, sys, tomllib

LEVELS = ["R0", "R1", "R2", "R3"]
HUMAN_LABEL = "human-approved"   # 由你（人）加上，表示 R3 的 PR 已经过你批准

# 改到这些路径，风险至少是 R3：最高依据、决策、治理规则、CI 与闸门自身、工单协作规则
R3_PATHS = [r"^docs/PRODUCT\.md$", r"^decisions/", r"^docs/GOVERNANCE\.md$", r"^\.github/", r"^scripts/ci_gate\.py$",
            r"^AGENTS\.md$", r"^tasks/README\.md$", r"^tasks/BOT_SETUP\.md$"]
# 改到这些路径，风险至少是 R2：接口契约、错误码登记、数据库迁移
R2_PATHS = [r"^contracts/", r"^docs/registers/ERROR_CODES\.md$", r"^server/src/db/migrations\.rs$"]

# 每个 R2 工单需要的非作者审查（GOVERNANCE §3 交叉审查表）：作者 -> 可接受的审查者
R2_REVIEWERS = {"bot-1": ["bot-3"], "bot-2": ["bot-1"], "bot-3": ["bot-2"]}
# R3：两名都必须是“其余两个 bot”
R3_REVIEWERS = {"bot-1": ["bot-2", "bot-3"], "bot-2": ["bot-1", "bot-3"], "bot-3": ["bot-1", "bot-2"]}


def max_level(*levels):
    """取多个风险等级中最高的；None 忽略。"""
    ok = [l for l in levels if l in LEVELS]
    return max(ok, key=LEVELS.index) if ok else "R3"


def level_from_paths(files):
    """按改动路径给出风险下限。"""
    level = "R0"
    for f in files:
        if any(re.search(p, f) for p in R3_PATHS): return "R3"
        if any(re.search(p, f) for p in R2_PATHS): level = "R2"
    return level


def ticket_risk(branch, tasks):
    """分支名形如 bot-2/7-fault-to-case：7 是 issue 号，到工单文件里查 risk。查不到返回 None。
    tasks：{issue 号: risk}，由调用者从 tasks/*.md 文件头读出。"""
    m = re.match(r"^bot-\d/(\d+)-", branch)
    return tasks.get(int(m.group(1))) if m else None


def label_risk(labels):
    found = [m.group(1) for l in labels if (m := re.fullmatch(r"risk:(R[0-3])", l))]
    return max(found, key=LEVELS.index) if found else None


def author_bot(login, accounts):
    """把 GitHub 登录名映射成 bot-N；映射表为空或找不到时返回 None。"""
    for bot, who in accounts.get("bots", {}).items():
        if who == login: return bot
    return None


def valid_approvals(reviews, head_sha, author):
    """每个审查者只看最新一条；必须是 APPROVED、针对当前最新提交、且不是作者本人。
    （作者推了新提交后旧批准自动不算数。）"""
    latest = {}
    for r in sorted(reviews, key=lambda r: r["submitted_at"] or ""):
        if r["state"] in ("APPROVED", "CHANGES_REQUESTED", "DISMISSED"):
            latest[r["user"]] = r
    return sorted(u for u, r in latest.items() if r["state"] == "APPROVED" and r["commit_id"] == head_sha and u != author)


def human_label_ok(events, humans):
    """human-approved 标签只有“人”加的才算：看最近一次 labeled 事件的操作者是否在 humans 名单里，
    且之后没有被 unlabeled。"""
    last = None
    for e in events:
        if e["label"] == HUMAN_LABEL and e["event"] in ("labeled", "unlabeled"): last = e
    return bool(last and last["event"] == "labeled" and last["actor"] in humans)


def bot_from_branch(branch):
    """共用账号模式下，PR 作者只能从分支名看出：bot-2/7-xxx 的作者是 bot-2；其他分支返回 None。"""
    m = re.match(r"^(bot-\d)/", branch)
    return m.group(1) if m else None


REVIEW_MARK = re.compile(r"^\[review\] bot=(\d) verdict=(approve|changes) sha=([0-9a-f]{7,40})\s*$", re.M)


def marker_approvals(comments, head_sha, author_bot_id):
    """共用账号模式：审查者在 PR 里发一行 `[review] bot=N verdict=approve sha=<提交号>` 表示审查结论。
    每个 bot 只看最新一条；必须针对当前最新提交（sha 是它的前缀，至少 7 位）；作者自己的不算。
    注意：所有 bot 用同一个 GitHub 账号，发评论的人无法核实，这是约定，不是强制。"""
    latest = {}
    for body in comments:
        for m in REVIEW_MARK.finditer(body):
            latest[f"bot-{m.group(1)}"] = (m.group(2), m.group(3))
    return sorted(b for b, (verdict, sha) in latest.items()
                  if verdict == "approve" and head_sha.startswith(sha) and b != author_bot_id)


def evaluate(pr, files, reviews, events, tasks, accounts, comments=()):
    """返回 (是否通过, 说明行列表)。pr: {draft, author, branch, head_sha, labels}。"""
    notes, ok = [], True
    t, l = ticket_risk(pr["branch"], tasks), label_risk(pr["labels"])
    if t or l:
        risk = max_level(t, l, level_from_paths(files))   # 工单风险、标签风险、路径下限，取最高
    else:
        risk = "R3"                                       # 既无工单风险也无标签：等级不明，按更高级处理
        notes.append("未找到工单风险或 risk:Rx 标签，按 R3 处理（等级不明取更高）")
    notes.append(f"风险等级：{risk}")

    if pr["draft"]:
        ok = False; notes.append("未满足：PR 还是草稿，转 ready 后才能合并")

    need = 2 if risk == "R3" else 1
    shared = accounts.get("mode") == "shared"
    if shared:
        # 共用账号模式：批准来自 PR 评论里的审查结论行（见 marker_approvals），审查者用 bot 编号表示
        ab = bot_from_branch(pr["branch"])
        approver_ids = marker_approvals(comments, pr["head_sha"], ab)
        notes.append("共用账号模式：审查结论取自 PR 评论里的 [review] 行；所有 bot 同一个账号，无法核实是谁发的，靠约定，不是强制")
        notes.append(f"有效审查（非作者、针对最新提交）：{approver_ids or '无'}，需要 ≥{need}")
        if len(approver_ids) < need:
            ok = False; notes.append(f"未满足：有效审查不足 {need} 名")
        if risk in ("R2", "R3") and ab:
            allowed = (R3_REVIEWERS if risk == "R3" else R2_REVIEWERS)[ab]
            missing = [a for a in allowed if a not in approver_ids] if risk == "R3" else ([] if set(approver_ids) & set(allowed) else allowed)
            if missing:
                ok = False; notes.append(f"未满足：{risk} 需要来自 {allowed} 的审查，还缺 {missing}")
        elif risk in ("R2", "R3"):
            notes.append("注意：不是 bot-N/ 开头的分支，没有核对“指定审查者”，只核对了数量")
    else:
        approvals = valid_approvals(reviews, pr["head_sha"], pr["author"])
        notes.append(f"有效批准（非作者、针对最新提交）：{approvals or '无'}，需要 ≥{need}")
        if len(approvals) < need:
            ok = False; notes.append(f"未满足：有效批准不足 {need} 名")
        # 指定审查者：只有配置了 bot 账号映射才检查；否则只数“非作者”，并明说没做这项检查
        bot = author_bot(pr["author"], accounts)
        if risk in ("R2", "R3") and accounts.get("bots") and bot:
            allowed = (R3_REVIEWERS if risk == "R3" else R2_REVIEWERS)[bot]
            got = {author_bot(u, accounts) for u in approvals}
            missing = [a for a in allowed if a not in got] if risk == "R3" else ([] if got & set(allowed) else allowed)
            if missing:
                ok = False; notes.append(f"未满足：{risk} 需要来自 {allowed} 的批准，还缺 {missing}")
        elif risk in ("R2", "R3"):
            notes.append("注意：.github/bot-accounts.json 未配置 bot 账号映射，没有核对“指定审查者”，只核对了“非作者”")

    if risk == "R3":
        if human_label_ok(events, accounts.get("humans", [])):
            notes.append(f"已有人工放行标签 {HUMAN_LABEL}" + ("（共用账号：无法区分是人还是 bot 加的，靠约定：bot 不得加此标签）" if shared else ""))
        else:
            ok = False; notes.append(f"未满足：R3 须由你加标签 {HUMAN_LABEL}（只认 humans 名单里的人加的）")
    return ok, notes


# ---------- 以下是读取 GitHub 数据的部分（在 Actions 里运行；单元测试不覆盖） ----------

def parse_json_stream(text):
    """把 gh --paginate 拼出来的“多个 JSON 数组首尾相连”正确解析成一个列表。
    用 raw_decode 逐个读，不靠正则切分（旧做法遇到内容里恰好有 `] [` 就会切错）。"""
    dec, i, items, text = json.JSONDecoder(), 0, [], text.strip()
    while i < len(text):
        obj, end = dec.raw_decode(text, i)
        items.extend(obj if isinstance(obj, list) else [obj])
        i = end
        while i < len(text) and text[i].isspace(): i += 1
    return items


def gh(path, paginate=False):
    cmd = ["gh", "api", path] + (["--paginate"] if paginate else [])
    out = subprocess.check_output(cmd, text=True)
    return parse_json_stream(out) if paginate else json.loads(out)


def load_tasks():
    """从 tasks/*.md 文件头读出 {issue 号: risk}。"""
    res = {}
    for f in glob.glob("tasks/[0-9][0-9]-*.md"):
        m = re.match(r"\+\+\+\n(.*?)\n\+\+\+", open(f, encoding="utf-8").read(), re.S)
        if m:
            fm = tomllib.loads(m.group(1))
            if "issue" in fm and "risk" in fm: res[int(fm["issue"])] = fm["risk"]
    return res


def main():
    repo, n = os.environ["REPO"], os.environ["PR_NUMBER"]
    p = gh(f"repos/{repo}/pulls/{n}")
    pr = {"draft": p["draft"], "author": p["user"]["login"], "branch": p["head"]["ref"],
          "head_sha": p["head"]["sha"], "labels": [l["name"] for l in p["labels"]]}
    files = [f["filename"] for f in gh(f"repos/{repo}/pulls/{n}/files?per_page=100", True)]
    reviews = [{"user": r["user"]["login"], "state": r["state"], "commit_id": r["commit_id"], "submitted_at": r.get("submitted_at")}
               for r in gh(f"repos/{repo}/pulls/{n}/reviews?per_page=100", True)]
    events = [{"event": e["event"], "label": e["label"]["name"], "actor": e["actor"]["login"]}
              for e in gh(f"repos/{repo}/issues/{n}/events?per_page=100", True) if e["event"] in ("labeled", "unlabeled")]
    accounts = json.load(open(".github/bot-accounts.json", encoding="utf-8"))
    comments = [c["body"] for c in gh(f"repos/{repo}/issues/{n}/comments?per_page=100", True)]
    ok, notes = evaluate(pr, files, reviews, events, load_tasks(), accounts, comments)
    text = "\n".join(("- " + x) for x in notes)
    print(text)
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8").write(f"## 合并闸门：{'通过' if ok else '未通过'}\n{text}\n")
    # 把结果写成提交状态（context=gate）。pull_request_target 触发的检查不一定挂在 PR 的最新提交上，
    # 所以直接给 PR 头提交写状态，分支保护的“必需检查”选 gate 这个名字（decisions/050）。
    if os.environ.get("POST_STATUS") == "1":
        desc = ("通过：" if ok else "未通过：") + "；".join(x for x in notes if x.startswith(("风险等级", "未满足")))
        subprocess.check_call(["gh", "api", "-X", "POST", f"repos/{repo}/statuses/{pr['head_sha']}",
                               "-f", f"state={'success' if ok else 'failure'}", "-f", "context=gate",
                               "-f", f"description={desc[:138]}"], stdout=subprocess.DEVNULL)
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
