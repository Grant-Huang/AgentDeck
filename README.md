# AgentDeck

个人 AI 工作桌面（AgentNexus 系列）。制造业运营（MOM）是首个桌面模式。当前处于**设计阶段**，尚无代码。

## 文档分四类

主文档**最多 6 份**，只写最新版本；历史在 `decisions/` 与 git 记录里（规则见 [AGENTS.md](AGENTS.md)）。

| 类别 | 文档 | 内容 |
|---|---|---|
| 主文档 | [docs/PRODUCT.md](docs/PRODUCT.md) | 产品宪章：做什么、不做什么、不能破的原则 |
| | [docs/DESIGN.md](docs/DESIGN.md) | 系统设计 |
| | [docs/MOM_DESK.md](docs/MOM_DESK.md) | MOM 桌面模式的业务内容 |
| | [docs/SIM_WORLD_FRAMEWORK.md](docs/SIM_WORLD_FRAMEWORK.md) | 仿真世界框架（世界由 MOM-MCP 提供） |
| | [docs/ROADMAP.md](docs/ROADMAP.md) | 里程碑 M1～M4：目标、原型、验收 |
| | [docs/GOVERNANCE.md](docs/GOVERNANCE.md) | 开发围栏与并行开发规则 |
| 里程碑细则 | [docs/milestones/M1_SCENARIOS.md](docs/milestones/M1_SCENARIOS.md) | M1 的场景矩阵、分析目录、对 MOM-MCP 的需求 |
| | [docs/milestones/M3_NODES.md](docs/milestones/M3_NODES.md) | M3 节点接入设计 |
| | [docs/milestones/M4_TEMPLATES.md](docs/milestones/M4_TEMPLATES.md) | M4 模板编排设计 |
| 登记册（只登记条目，不写长文） | [docs/registers/GLOSSARY.md](docs/registers/GLOSSARY.md) | 术语表 |
| | [docs/registers/ERROR_CODES.md](docs/registers/ERROR_CODES.md) | 错误码 |
| | [docs/registers/CONCEPT_VOCAB.md](docs/registers/CONCEPT_VOCAB.md) | 概念词表 |
| | [docs/registers/CONNECTOR_STANDARD.md](docs/registers/CONNECTOR_STANDARD.md) | 连接器标准 |
| | [docs/registers/OPEN_ISSUES.md](docs/registers/OPEN_ISSUES.md) | 待讨论事项 |
| | [docs/registers/ALIGNMENT_CHECKLIST.md](docs/registers/ALIGNMENT_CHECKLIST.md) | 阶段性对齐清单与最近一次审查结果 |
| 地图 | [docs/maps/README.md](docs/maps/README.md) | 功能地图与体验地图（`feature-map.toml`、`experience-map.toml`） |
| 输入资料（来源原文，不在此改写） | [docs/inputs/SIM_SCENARIOS.md](docs/inputs/SIM_SCENARIOS.md) | 四个仿真车间的场景设计 |
| | [docs/inputs/WORLD_ADAPTER_MES_INTEGRATION_DESIGN.md](docs/inputs/WORLD_ADAPTER_MES_INTEGRATION_DESIGN.md) | 统一接入 MES 与员工授权（设计提案） |
| 开发任务单（草案） | [tasks/README.md](tasks/README.md) | 并行开发的任务单与全局规则 |
| 历史 | [decisions/](decisions/) | 决策记录，一个文件一个决策 |

## 检查
```bash
python3 scripts/check_docs.py   # 文档对齐的机械检查
python3 scripts/check_maps.py   # 功能地图与体验地图的引用检查
python3 scripts/check_tasks.py  # 任务单校验（路径不重叠、依赖无环）
```
