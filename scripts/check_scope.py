#!/usr/bin/env python3
"""检查“这个分支改动的文件，是否都在工单的可改范围（scope）内”。
用法：python3 scripts/check_scope.py <工单号> [基线，默认 origin/main]
放行：工单自己的文件（tasks/NN-*.md）、工单 scope 里列出的路径、共享登记点（见 check_tasks.py 的 SHARED，须只追加）。
超出范围的文件会列出并返回 1：要么把改动撤回，要么在 PR 描述里说明并让审查者决定是否扩大 scope。"""
import glob, re, subprocess, sys, tomllib

def rx(pattern):
    """把 scope 里的路径模式转成正则：** 匹配任意层级，* 只匹配一层；以 / 结尾或不含通配符的目录整体算在内。"""
    out, i = "", 0
    while i < len(pattern):
        if pattern.startswith("**", i): out += ".*"; i += 2
        elif pattern[i] == "*": out += "[^/]*"; i += 1
        else: out += re.escape(pattern[i]); i += 1
    return re.compile("^" + out + "$")

def main():
    if len(sys.argv) < 2: sys.exit(__doc__)
    tid, base = sys.argv[1], (sys.argv[2] if len(sys.argv) > 2 else "origin/main")
    files = glob.glob(f"tasks/{tid}-*.md")
    if not files: sys.exit(f"找不到工单 {tid}")
    txt = open(files[0], encoding="utf-8").read()
    fm = tomllib.loads(re.match(r"\+\+\+\n(.*?)\n\+\+\+", txt, re.S).group(1))
    scope = fm["scope"]
    if not scope: sys.exit(f"工单 {tid} 还没有 scope：先在自己的工单文件里填好（第一次提交）")
    shared = set(re.findall(r'"([^"]+)"', re.search(r"SHARED = \{(.*?)\}", open("scripts/check_tasks.py", encoding="utf-8").read(), re.S).group(1)))
    changed = subprocess.check_output(["git", "diff", "--name-only", f"{base}...HEAD"], text=True).split()
    pats = [rx(p) for p in scope]
    bad, used_shared = [], []
    for f in changed:
        if f == files[0].replace("\\", "/") or any(r.match(f) for r in pats): continue
        if f in shared: used_shared.append(f); continue
        bad.append(f)
    for f in used_shared: print(f"共享登记点（须只追加，审查者核对）：{f}")
    for f in bad: print(f"超出范围：{f}")
    print(f"工单 {tid}：改动 {len(changed)} 个文件，超出范围 {len(bad)} 个")
    sys.exit(1 if bad else 0)

main()
