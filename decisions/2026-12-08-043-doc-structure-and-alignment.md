# 2026-12-08-043 文档结构：主文档限数、只写最新、历史单放；阶段性对齐审查

- 来源：用户要求（2026-12-08）；主文档数量 6 与四类划分为起草者提议，待用户确认，可调整
- 修改条款：新增 `docs/registers/ALIGNMENT_CHECKLIST.md`、`scripts/check_docs.py`；AGENTS.md；文档目录重组

## 内容
- 主文档限定 6 份（PRODUCT、DESIGN、MOM_DESK、SIM_WORLD_FRAMEWORK、ROADMAP、GOVERNANCE），不可无限扩展；其余分为里程碑细则、登记册、输入资料、地图四类。
- 主文档只写最新版本；历史保存在 `decisions/` 与 git 记录里。
- 每个阶段按对齐清单审查：先跑自动检查，再按人工项逐条审，结果写入清单末尾，覆盖上一次。以后一直如此。
