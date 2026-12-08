#!/usr/bin/env python3
"""ci_gate.py 的单元测试（不联网）。用法：python3 scripts/test_ci_gate.py"""
import importlib.util, os, sys, unittest

spec = importlib.util.spec_from_file_location("ci_gate", os.path.join(os.path.dirname(__file__), "ci_gate.py"))
g = importlib.util.module_from_spec(spec); spec.loader.exec_module(g)

SHA = "abc123"
ACCOUNTS = {"bots": {"bot-1": "u1", "bot-2": "u2", "bot-3": "u3"}, "humans": ["owner"]}
NO_MAP = {"bots": {}, "humans": ["owner"]}
TASKS = {7: "R2", 9: "R3", 5: "R1"}

def pr(branch="bot-2/7-x", author="u2", draft=False, labels=()):
    return {"draft": draft, "author": author, "branch": branch, "head_sha": SHA, "labels": list(labels)}

def rev(user, state="APPROVED", sha=SHA, t="2026-01-01T00:00:00Z"):
    return {"user": user, "state": state, "commit_id": sha, "submitted_at": t}

class Gate(unittest.TestCase):
    def run_(self, p, files=("server/src/features/case/x.rs",), reviews=(), events=(), accounts=ACCOUNTS):
        return g.evaluate(p, list(files), list(reviews), list(events), TASKS, accounts)[0]

    def test_draft_blocked(self):
        self.assertFalse(self.run_(pr(draft=True), reviews=[rev("u1")]))

    def test_r2_needs_designated_reviewer(self):
        self.assertTrue(self.run_(pr(), reviews=[rev("u1")]))          # bot-2 的 R2：bot-1 审
        self.assertFalse(self.run_(pr(), reviews=[rev("u3")]))         # bot-3 不是指定审查者
        self.assertFalse(self.run_(pr(), reviews=[]))

    def test_author_cannot_approve_self(self):
        self.assertFalse(self.run_(pr(), reviews=[rev("u2")]))

    def test_stale_approval_ignored(self):
        self.assertFalse(self.run_(pr(), reviews=[rev("u1", sha="old")]))

    def test_changes_requested_overrides_earlier_approval(self):
        self.assertFalse(self.run_(pr(), reviews=[rev("u1", t="2026-01-01"), rev("u1", "CHANGES_REQUESTED", t="2026-01-02")]))

    def test_r3_needs_two_reviewers_and_human_label(self):
        p9 = pr("bot-2/9-x")
        both = [rev("u1"), rev("u3")]
        self.assertFalse(self.run_(p9, reviews=both))                                   # 缺人工标签
        ev = [{"event": "labeled", "label": g.HUMAN_LABEL, "actor": "owner"}]
        self.assertTrue(self.run_(p9, reviews=both, events=ev))
        self.assertFalse(self.run_(p9, reviews=[rev("u1")], events=ev))                  # 只有一名审查者
        bot_label = [{"event": "labeled", "label": g.HUMAN_LABEL, "actor": "u2"}]
        self.assertFalse(self.run_(p9, reviews=both, events=bot_label))                  # bot 自己加的标签不算
        removed = ev + [{"event": "unlabeled", "label": g.HUMAN_LABEL, "actor": "owner"}]
        self.assertFalse(self.run_(p9, reviews=both, events=removed))

    def test_paths_force_r3(self):
        # 工单是 R2，但改了 decisions/ → R3，需要人工标签
        self.assertFalse(self.run_(pr(), files=["decisions/x.md"], reviews=[rev("u1"), rev("u3")]))

    def test_unknown_risk_is_r3(self):
        self.assertFalse(self.run_(pr("claude/foo", "u2"), reviews=[rev("u1"), rev("u3")]))

    def test_label_risk_for_non_ticket_pr(self):
        self.assertTrue(self.run_(pr("claude/foo", "u2", labels=["risk:R1"]), files=["docs/maps/x.toml"], reviews=[rev("u1")]))

    def test_r1_needs_any_non_author(self):
        self.assertTrue(self.run_(pr("bot-1/5-x", "u1"), reviews=[rev("u2")]))

    def test_no_account_map_still_requires_non_author(self):
        self.assertTrue(self.run_(pr(), reviews=[rev("anyone")], accounts=NO_MAP))
        self.assertFalse(self.run_(pr(), reviews=[rev("u2")], accounts=NO_MAP))

if __name__ == "__main__":
    unittest.main(verbosity=1)
