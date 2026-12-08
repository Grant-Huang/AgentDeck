# AgentDeck 协作约定

- 文档使用简体中文。
- `docs/PRODUCT.md` 是最高依据；修改它须单独成 PR，先在 `decisions/` 写决策（来源必须是用户确认），见其 §6。
- 一个设计要求只在一处写，其他地方引用，避免重复和不一致；错误码登记在 `docs/registers/ERROR_CODES.md`。
- 先登记验收用例再实现（MOM_DESK“验收与演进”）。
- 未经用户确认的设计标为“草案”，待讨论项记入 `docs/registers/OPEN_ISSUES.md`，不得自行猜测。
- 不沿用旧代码（decisions/003）。
- 用浅显的话写作和回答。缩略语或术语第一次出现时，用括号给一句话解释；统一解释放在 `docs/registers/GLOSSARY.md`。
- 主文档最多 6 份，只写最新版本，历史在 `decisions/` 与 git；不得新增主文档，除非用户确认（decisions/043）。
- 每个阶段结束，按 `docs/registers/ALIGNMENT_CHECKLIST.md` 审查对齐；提交前运行 `python3 scripts/check_docs.py` 与 `python3 scripts/check_maps.py`、`python3 scripts/check_tasks.py`。
- 工单的 PR 描述写 `Closes #<issue号>`，由 GitHub 在合并时自动关闭 issue；不要为“标记 done”另开 PR，也不要改工单的 `status`（tasks/README、decisions/048）。
