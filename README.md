# AgentDeck

个人 AI 工作桌面（AgentNexus 系列）。制造业运营（MOM）是首个桌面模式。当前处于**设计阶段**，已有可启动的空壳（工单 01）。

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
| 开发工单 | [tasks/README.md](tasks/README.md) | 垂直切片工单、格式与全局规则 |
| 历史 | [decisions/](decisions/) | 决策记录，一个文件一个决策 |

## 检查
```bash
python3 scripts/check_docs.py   # 文档对齐的机械检查
python3 scripts/check_maps.py   # 功能地图与体验地图的引用检查
python3 scripts/check_tasks.py  # 工单校验（依赖无环、前沿工单范围不重叠；加 --online 以 issue 状态算前沿）
python3 scripts/check_scope.py 02  # 本分支改动是否都在工单 02 的可改范围内
```

## 本地运行
**工具链版本**：Rust 1.100.0（由 `rust-toolchain.toml` 固定，rustup 会自动安装）；Node 22；Python 3（跑检查脚本）；浏览器测试用 Playwright 的 Chromium（首次需 `cd web && npx playwright install chromium`）。

```bash
make up      # 构建并启动服务端（127.0.0.1:8787）与前端（127.0.0.1:5173），失败时说明原因
make up-world  # 一条命令同时启动 MOM-MCP 只读通道（W-A 场景）与 AgentDeck，见下“仿真世界”
make down    # 停止（make up / make up-world 都用它停）
make test    # Rust 单元/接口测试 + 前端类型检查
make test-world  # 用真实 MOM-MCP 的世界时钟测试（默认被忽略的那几条）
make smoke   # 浏览器冒烟测试（自动启动并接入真实 MOM-MCP、测完停止）
make check   # 提交前一条命令：文档/地图/任务单三项检查 + 全部测试
```
启动后打开 http://127.0.0.1:5173/ ，页面显示服务端版本与核心库、模式库的版本。数据库文件在 `data/`，日志与进程号在 `.run/`，均不进仓库。可用环境变量 `AGENTDECK_PORT`、`AGENTDECK_DATA_DIR` 调整端口与数据目录。

悬浮会话（工单 15）要用云端模型时，设三个环境变量（OpenAI 兼容接口，密钥只经环境注入，不进仓库、不进日志）：`AGENTDECK_MODEL_BASE_URL`（接口根地址，如 `https://api.example.com/v1`）、`AGENTDECK_MODEL_API_KEY`（密钥）、`AGENTDECK_MODEL_NAME`（模型名）。不设时聊天接口返回 `E_MODEL_NOT_CONFIGURED`，其余功能不受影响。

## 仿真世界（工单 03）
登录后首页顶部固定显示“仿真”标识、世界时钟（第几天几点）、调速比例，全部只读；读数来自 MOM-MCP 的**只读通道**（`get_run.clock`），不是夹具。

```bash
make up-world            # 默认种子 42；换种子：make up-world SEED=7
make down                # 停止
```

`make up-world` 做的事（顺序按 MOM-MCP 的 [W-A 宿主启动说明](https://github.com/Grant-Huang/MOM-MCP/blob/11e4b49b502a351ea3e8b48f5c51ce38c9ef9026/docs/WA_HOST_STARTUP.md)，决策 047、049）：
1. `scripts/world/build_mom.sh` 取得并构建固定提交的 MOM-MCP（源码放 `.tmp/MOM-MCP`，产物放 `.tmp/mom-target`，都不进仓库；首次约 1 分钟，之后很快）。
2. 服务端启动时，先用受信通道（能写的那条，只在启动时短暂使用）：激活 W-A 的 6 个工位设置 → 打开 `wa-cnc` 场景 → 带种子得到独立运行。
3. 核对场景指纹，**一致才发布只读绑定**；不一致就停在发布之前并报告脱敏摘要（错误码 `E_WORLD_FINGERPRINT`）。指纹缺失记“指纹缺失”，没有期望值记“未核对”，两者都不算“已对齐”。
4. 为这个运行启动带 `--world-read-run` 的只读连接。之后页面只经它读世界；它读别的运行会被拒绝，也没有写工具。

每次启动都会清空 `data/mom/` 重建，所以同一场景、同一种子启动多少次，首页读数都一致。种子只经受信通道传递，不写日志、不进接口回包、不进数据库。

相关环境变量（都由 `make up-world` 设置好，手动启动时才需要自己设）：

| 变量 | 含义 |
|---|---|
| `AGENTDECK_MOM_BIN` | MOM-MCP 可执行文件。不设就不接入世界，页面显示“世界来源不可用（`E_WORLD_UNAVAILABLE`）”，其余功能照常 |
| `AGENTDECK_WORLD_SEED` | 仿真种子（非负整数，设了 `AGENTDECK_MOM_BIN` 就必填） |
| `AGENTDECK_WORLD_SITE` | 生产站点，默认 `SITE-A` |
| `AGENTDECK_EXPECTED_FINGERPRINT` | 期望的场景指纹，用于启动时核对（可选） |
| `AGENTDECK_SIM_SPEED` | 调速比例（每秒推进的虚拟分钟数，正数，可选）。不设页面显示“未知”，不会当成 1 倍 |

**依赖**：除上面的工具链（Rust、Node、Chromium）外，还需要 `git`；能访问 GitHub（读 [MOM-MCP 仓库](https://github.com/Grant-Huang/MOM-MCP)，需有读取权限）和 Rust 包仓库（crates.io）。MOM-MCP 自己的 Rust 版本由它的 `rust-toolchain.toml` 决定，目前也是 1.100.0。

### 后台控制命令（工单 05）
选场景、启动、停止、调速、重置仿真世界，只能在**本机命令行**里做，桌面没有任何控制入口；每条命令都要输入与桌面登录相同的口令。

```bash
make up-world                      # 先启动（后台控制只在接入了仿真世界时可用）
make ctl ARGS="status"             # 看是否在运行、调速比例、世界分钟
make ctl ARGS="speed 30"           # 调速：每秒推进 30 个虚拟分钟（会先列出待批准卡并要求确认）
make ctl ARGS="start"              # 启动（须先设置过调速比例）
make ctl ARGS="stop"               # 停止
make ctl ARGS="reset"              # 重置回第 1 天 00:00（要确认；重置后保持停止，调速比例保留）
make ctl ARGS="scenario wa-cnc"    # 选场景（M1 只有 wa-cnc；等于重新打开，要确认）
```
- 在终端里会提示输入口令（不回显）。脚本里没有终端时，口令从标准输入第一行读，需确认的命令要加 `--yes`；`--yes` 只是跳过询问，说明和待批准卡仍会打印。
- 命令不走 HTTP：它们经数据目录 `control/control.sock`（Unix 套接字，目录 700、文件 600，只有本机同一登录用户连得上）。浏览器、登录态、Agent 工具面都碰不到。
- 没有口令或口令错：命令被拒绝（`E_CONTROL_DENIED`，命令行退出码 2）、留痕、世界不变。留痕里不含口令。
- 需要确认的命令：第一次返回一次性确认令牌（`E_CONTROL_CONFIRM`）；带令牌再发一次才生效。令牌只对原命令有效、只能用一次、60 秒过期。
- 调速比例的单位是“每秒推进的虚拟分钟数”（1～600），由服务端的调度循环实际执行，所以首页显示的就是实际用于调度的值。没设置过时显示“未知”。
- 调度对 MOM-MCP 逐分钟推进（它的 `advance_to` 只接受“下一分钟”）；推进失败会自动停止并留痕，不反复重试。

## 代码目录（已确认，见 [GOVERNANCE 第 3 节](docs/GOVERNANCE.md)）
- `server/`：Rust 服务端；按特性分模块放在 `server/src/features/`，数据库与迁移在 `server/src/db/`
- `web/`：React + TypeScript 前端；按特性分目录放在 `web/src/features/`
- `contracts/`：接口契约（OpenAPI）；前端类型由它生成（`cd web && npm run gen:api`）
