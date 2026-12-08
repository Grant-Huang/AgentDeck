# AgentDeck 系统设计

**范围**：系统怎么搭：架构、Agent 协作、审批与动作执行、数据与一致性、连接器、概念词表、图表能力卡、分析口径管理、非功能目标。不含 MOM 业务内容（见 MOM_DESK）和仿真世界（见 SIM_WORLD_FRAMEWORK）。

## 产品定位与架构

AgentDeck 是个人 AI 工作桌面（AgentNexus 系列）。用户通过统一桌面提问、委派、取证和审批；后台 Agent 按确定性规则执行。制造业运营（MOM）是首个桌面模式，开发流水线是第二个模式。会话管理沟通，Task 管理工作，Business Object 管理业务事实。

```mermaid
flowchart TB
    UI[统一桌面] --> C[C-Agent 会话前台]
    C --> D[Decision Harness: Router + Policy]
    D --> O[O-Agent: 编排与执行组]
    O --> A[内置 / CLI / ACP / A2A / 节点]
    A --> S[S-Agent: 结果整合]
    S --> C
    K[记忆与上下文] --> C
    UI --> M[MOM 模式包]
    M --> W[World Adapter]
    W --> F[DES / Mock MES / 生产系统]
    M --> I[统一身份与审批]
    O --> I
```

**共用核心**：桌面外壳、会话与决策、执行引擎、记忆与上下文、连接器与 Agent 接入、身份与审批、事件与日志。

**模式包**：卡片模板、组件目录、布局、默认专业 Agent 与连接器、术语、业务对象及状态机。业务对象仅由所属模式包服务端模块读写；核心不直接访问业务表。模式包之间不互调、不共享业务数据。核心与模式包通过身份审批、事件、连接器与工具接口交互。

### 设计原则

- 模型负责理解和建议，程序负责权限、风险、调度、状态与审批裁决；风险只能由规则升高，不能降低。
- 用户面对统一会话入口；指名专业 Agent 时由其直接回答并署名。主动意见经提醒管道进入私聊，不插入当前会话。
- 执行失败如实报告，不静默换人；执行组成员显式配置且同类型、同角色。
- 状态、结果、证据和事件持久化；跨机器使用统一任务 ID 追踪。
- 人的批准不可由 Agent 代替；业务写入必须经过受控闭环。

## 术语与实施范围

| 术语 | 含义 |
|---|---|
| 桌面模式 | MOM 等，决定组件、布局、业务对象；可在桌面内切换（PRODUCT §1） |
| 世界类型 | 真实或仿真，在模式最底层设置中定义，一次只支持一种，不可相互切换（PRODUCT CH-P8） |
| 事件 / 案例 | 事件是世界来源的原始记录；案例是针对需处置事项建立的业务对象，标识 `case_id` |
| 级别 P0～P3 | 案例或事件的严重度 |
| 里程碑 M1～M4 | 实施阶段，定义见 [ROADMAP.md](ROADMAP.md)；与级别无关 |
| W-A～W-D | 验证车间：W-A CNC 离散机台，W-B 机加线，W-C 装配，W-D SMT（MOM_DESK） |

**范围（草案）**：见 [ROADMAP.md](ROADMAP.md)。语音暂缓，不设计。未实现部分按 PRODUCT CH-P9 先用登记过的 Mock。

## 桌面与业务模式

桌面支持日常、分屏、专注布局，提供会话、任务、证据、历史、设置及模式切换。图表与卡片由白名单组件渲染（白名单即已登记的图表能力卡，见“图表能力卡”）；模式名位于系统固定位置，浮动会话框不随模式切换移动。

| 组成 | MOM |
|---|---|
| 卡片 | 运营案例、批准、图表 |
| 布局 | 运营首页五个栏目（见 MOM_DESK，decisions/039） |
| Agent / 连接器 | World Adapter（见 CONNECTOR_STANDARD） |
| 业务对象 | 案例、方案版本、审批、动作账本 |

身份、个人记忆、通用会话、Agent 接入和外发脱敏跨模式共享；业务数据、业务记忆、布局、提醒预算按模式隔离。会话引用某模式业务对象后归属该模式，否则为通用会话。模式不是权限，切换无需重新认证，不暂停任务；原模式提醒与待批准卡收起，切回恢复，批准有效期不变。批准只能在所属模式的批准卡完成。

MOM 通过 World Adapter 执行 Observe → Propose → 人批准 → Execute → Confirm。DES 与 Mock MES 用于仿真，生产系统接入须满足身份映射与写入门控。运营频道仅在 MOM 显示。

第二个桌面模式（自主开发流水线）待用户明确要求后再设计，本文不含其设计。先实现 MOM 一个具体模式，第二个模式明确后再抽取通用框架；不预先构建动态模式包系统。

## 会话、决策与上下文

| 组件 | 职责 |
|---|---|
| C-Agent / Conversation | 回合判断、追问、直接回答、跟进、会话串行控制 |
| Decision Harness / Router + Policy | 意图、任务分类、风险补齐、确定性授权与质检规则 |
| O-Agent / Orchestrator | 任务创建、租约、执行、取消、质检、返工、模板汇合 |
| S-Agent / Composer | 结果与证据整合、交付；模型失败时退回固定模板 |

回合先判断动作，再生成回答或派发任务。直接回答流式推送，过滤思考段，最终消息持久化；流式失败退回非流式。派发只等待决策，不等待任务完成。同一会话串行处理。

判断优先级：跟进运行中任务 → 必须委派（精确计算、时间、文件读写、仓库修改、按配置审查）→ 缺少必要信息时追问 → 直接回答。补充要求先重新路由并通过 Policy，再取消旧任务、合并要求重新派发；路由失败保留旧任务。Router 在 general、coding、reviewer 全部类别中选择，不因执行者缺失改派。

### 指名 Agent

`@<token>` 在 Router 前解析，token 到空白为止；优先匹配 agent_id，其次唯一 display_name。不存在或歧义返回 HTTP 400 和 candidates，不静默回退。命中后使用 `RouteDecision.preferred_agent` 指定租约首选；忙碌只等待该 Agent，不在组内则报错。风险、审批与调度规则照常执行。发送给模型的问题剥离指名记号，原文保留轨迹；消息与事件携带 `answered_by {agent_id, display_name}`。不支持 Agent 互相 @ 或广播群聊。

### 记忆与上下文

个人记忆支持保存、纠正、撤回；偏好与风格经预览确认后在下一会话生效。会话资料由任务回执、有效事实记忆、风格及相关内省发现组成，按作用域、有效期与预算选材。

判断线索只进入路由请求；执行上下文与资料快照 `exec_material` 分离，提交时持久化。执行资料仅按角色与执行者类型注入本机执行者，外部 A2A 不下发。撤回时清扫未终态任务上下文并记录影响。回答级资料留痕保存元信息，不保存资料正文；撤回或过期在查询时标记状态。

### 模型调用

判断、路由、工具调用和审查使用结构化 JSON：提取 JSON → 格式校验 → 业务校验 → 带错误反馈重试（默认 2 次）→ 明确失败。支持 json_schema、json_object、prompt_only；使用扁平必填字段及封闭枚举。判断与回答可分别配置模型。后端支持槽位调度、上下文预算裁剪、限速退避、熔断和截断重试。LLM 使用云端服务（decisions/007）。

## 任务执行与协作契约

| 交接 | 数据 |
|---|---|
| 外壳 → C-Agent | `Message {role, content}`、入口与作用域 |
| C-Agent → Decision Harness | 历史窗口、判断线索；输出 `TurnDecision` |
| Decision Harness → O-Agent | `RouteDecision {task_class, execution_role, required_tools, risk_level, reason, template_id, deliverable, slots_ok}`；`PolicyVerdict {auto_execute, needs_review, notes, candidates}` |
| O-Agent → 执行者 | `TaskSpec {task_id, conversation_id, goal, context, route}`；`Assignment` 租约 |
| 执行者 → O-Agent → S-Agent | `TaskResult {status, summary, artifacts, evidence, errors}`、`ReviewVerdict`、任务事件 |

```mermaid
stateDiagram-v2
    [*] --> CREATED
    CREATED --> QUEUED
    CREATED --> NEEDS_HUMAN: 待批准
    NEEDS_HUMAN --> QUEUED: 批准或返工
    QUEUED --> RUNNING
    RUNNING --> VERIFYING
    RUNNING --> COMPLETED
    RUNNING --> FAILED
    VERIFYING --> COMPLETED
    VERIFYING --> NEEDS_HUMAN: 待验收
    VERIFYING --> QUEUED: 返工
    VERIFYING --> FAILED
    NEEDS_HUMAN --> COMPLETED: 验收通过
    NEEDS_HUMAN --> FAILED: 返工耗尽
    CREATED --> CANCELLED
    QUEUED --> CANCELLED
    RUNNING --> CANCELLED
    VERIFYING --> CANCELLED
    NEEDS_HUMAN --> CANCELLED
```

终态不可逆。NEEDS_HUMAN 无 result 为待批准，有 result 为待验收。状态转换由数据库条件 UPDATE 原子守卫；取消与完成先写入者生效，重复批准只执行一次，写库与状态推送同锁。超时从首次取得租约开始计时，首次排队不计，返工排队计入。重启只重排未起跑的非模板单任务；RUNNING / VERIFYING 标记失败，模板家族不重驱。

### 执行者与执行组

支持 builtin（General、Reviewer）、CLI（Codex）、ACP（opencode、pi、Claude、Cursor 等）、远程节点及准入后的外部 A2A。能力卡声明 id、kind、agent_type、role、location、max_concurrent、enabled 与 disabled_reason。

执行组按配置顺序选择首个空闲成员，跳过离线或未安装成员；全部忙则排队，全部不可用报 `E_ROUTE_NO_AGENT`。无显式配置时按内置 → Codex → 本机 ACP（自定义优先）→ 节点选择。执行失败不换人。先记录执行者再进入 RUNNING，质检前归还租约。

ACP 通过子进程 stdio 握手、创建会话、执行任务、接收进度与权限请求。权限模式为 allow_all（默认）、read_only、deny_all；请求全部留痕。CLI 使用参数模板调用 codex exec。取消和超时清理进程组；Windows 仅保证直接子进程清理。Git 证据使用独立临时索引，不修改真实暂存区；兜底差异可能含任务前改动，失败明确标记不可用。

### 质检与结果整合

coding 及生成文档的 general 任务须质检，reviewer 任务不再质检（Reviewer 可配置关闭）。通过则完成；不通过带问题清单返工，默认最多一次；耗尽则失败；审查错误或需人工判断进入待验收。用户主动审查支持 reviewer（默认）、direct、auto；文件或仓库审查由 general / coding 执行，Reviewer 本身不能读文件。

结果区分事实、推断、待核实；外部 A2A / 节点产出标记未经核实，内置执行者附工具证据。程序补齐被遗漏的风险提示。只呈现当前权威 Run，迟到事件不得覆盖状态；跨任务聚合采用只读投影与逐条证据链接，不改写原产物。

## 工具与模板编排

General 通过结构化 action（tool_call / final）循环调用工具。研究报告采用固定流程：结构化大纲（1–5 章，每章 1–2 查询）→ 去重并行检索 → 并行写章 → 按序汇合、真实链接与摘要。全部检索失败则失败；过半章节成功才算完成，缺章明确标记，不编造补齐。默认检索上限 6、写章并发 3。

能串行完成的工作交给单 Agent；只有独立长分支才使用注册模板并行，不允许模型现场生成 DAG。Router 仅选择 template_id、deliverable、slots_ok；未命中、字段不符或 slots_ok=no 时退回单 Agent。

模板注册时校验无环、能力匹配、分支不超过槽位、上下游字段闭合。模板声明 required_slots、branches（id、capability、serial_steps、output_required）及 join；分支内部步骤由 Agent 串行执行。首批模板为 quote、stop_line、release。

分支统一返回 `{branch_id, status, missing, payload}`；status 为 ok / missing / failed。ok 必须包含且仅包含声明字段，其他状态 payload 为空。汇合覆盖全部分支，缺席标记 missing，禁止其他分支代填；join 按声明落盘，原子去重。Composer 仅依据汇合结果交付。

### 模板生命周期

注册表是运行时唯一权威：`{template_id, version, source, template_json, promoted_at, evidence_ref}`。source 为 builtin 或 data_collection；版本不覆盖，旧版本保留。现有任务只存 template_id，运行时解析最近可执行版本，历史按注册时间追溯。

目标流程：Data Collection 发布快照 → RelOS 关系强化、置信度与人工审核 → Executable 晋升校验 → 注册 → Router 匹配 → 用户确认匹配卡 → 执行。匹配卡显示模板版本、来源、分支交付物与槽位缺口；拒绝退回单 Agent，每任务独立确认。执行缺口、缺字段、拒绝原因与反复失败边只回流候选池；不得自动晋升或修改线上模板。RelOS 关系不作为运行时执行边。本节整体属后续范围，首期不实现。

## 节点与 Agent 接入

`an-node` 在远端机器发现并启动本机 ACP Agent，负责权限、工作目录及证据。mDNS 服务 `_agentdeck._tcp.local.` 自动发现，也支持按地址添加。六位配对码有效 10 分钟、一次性使用，错误五次换码；配对后使用长期令牌。默认每 15 秒刷新 Agent 列表，离线跳过，恢复自动唤醒队列；执行中断线任务失败。节点独立检查并发，断开执行连接时终止 Agent。

| 节点接口 | 认证 |
|---|---|
| GET /node/info | 无 |
| POST /node/pair | 配对码 |
| GET /node/agents、GET /node/diagnostics | 令牌 |
| POST /node/run | 令牌；实时 progress，最终 result 或 error |

本机 Agent 自动发现仅检查命令存在，不执行命令。接入目录提供配置、握手、诊断与准入。外部 Agent binding 仅可在 Contracted 阶段登记或修改；Active 后不得重复 activate 修改 endpoint、role、agent_type、max_concurrent，违规返回 409。撤权或凭证代际失效后拒收结果。

配置修改先生成提议与一次性确认凭证，再由用户确认写入托管配置，保留 10 个历史版本；不得与主配置冲突，不得保存明文环境变量值。诊断优先本机只读检查，不读凭证正文；外部帮手诊断必须先脱敏、展示完整预览并取得一次性同意，临时实例拒绝全部权限、使用空工作目录。

## 安全、身份与审批

- 服务端统一 Principal 与 authorize 入口；查询、引用、通知、检索、执行按认证身份和授权范围过滤，未授权不泄漏资源；撤回后清理预览与缓存。测试身份仅在显式测试模式采信，正式模式忽略夹具头。多人授权扩展冻结。
- 批准绑定操作者、参数版本、有效期与展示内容，记录批准人、时间和摘要，一次性幂等消费。MOM 案例卡与桌面审批网关使用同一审批模型，不合并 API。
- 人凭证隔离为核心能力，须在首个写动作之前（M1 的第一步）完成：浏览器口令或配对码换取 HttpOnly、SameSite=Strict cookie，校验 Origin；服务端只存口令哈希，凭证不进入 Agent 环境、工作目录或日志。覆盖任务批准、桌面审批、MOM/World Adapter 批准、准入及配置确认。真实登录与生产身份映射另行设计。
- 外发守卫覆盖已登记工具、LLM、A2A 出口；enforce 拒发或故障关闭，audit 记录放行。外部 A2A goal/context 分字段检查，执行资料不下发。未登记出口仍是覆盖缺口。
- 本机 HTTP Host 仅允许 localhost、127.0.0.1、[::1] 且端口匹配；非法或不一致 authority 在 handler、静态资源和 SSE 前拒绝（403 / E_HTTP_HOST），不信任转发头。Host 校验不替代身份认证。
- 节点使用明文 HTTP，令牌明文保存，仅适合可信局域网或私有网络；不得直接暴露互联网。文件工具限制工作目录但未防符号链接越界；ACP 默认 allow_all，不能拦截绕过权限请求的操作。提示词注入、恶意本机程序及操作系统级隔离仍是残余风险。

## 审批与动作执行

本节细化“人批准 → Execute → Confirm”。

**动作类型目录**（decisions/011）：每种动作在模式包代码中声明参数模式、前提、Execute 调用和核验预期；方案、批准、复核、核验均以它为单位。M1 登记预警维修相关动作，至少含“预防维修”和“不处理”，其余在登记 M1 验收用例时定。动作同时声明占用的对象；批准时发现对象已被另一个待执行或执行中的动作占用，批准卡展示冲突，由人决定，不自动拒绝，且人须写明依据（decisions/017）。

**审批对象**：绑定操作者、方案版本与参数版本、有效期和展示内容（见“安全、身份与审批”）。状态：待批准 → 已批准（一次性消费）｜已驳回｜已过期｜已被取代（方案出现新版本）。

**有效期口径**：以世界时钟的分钟计，仿真为虚拟分钟，与 SIM_WORLD_FRAMEWORK“审批时限”的 `expires_in_minutes` 一致。世界时钟暂停时有效期同停（decisions/010）。

**执行前复核**（decisions/010）：方案记录“前提”（MOM_DESK）。Execute 之前，World Adapter 重新 Observe 核对前提；前提不再成立则不执行，批准作废，展示差异，案例回到方案拟订并重新 Propose，由用户重新批准，不静默执行。前提须为程序可判定的结构化条件，由动作类型目录声明。

**动作账本**（对应 CH-P6）：

| 状态 | 含义 |
|---|---|
| 已提交 | 固定代码已向源系统发出写入 |
| 已受理 | 源系统受理 |
| 已核验 | 回读核验与预期一致；**只有此状态才可标记完成** |
| 被拒 | 源系统业务拒绝，保留其 `code`，如实展示（CH-P3） |
| 结果未知 | 超时或断连；先按原幂等键和参数查询，不得换键重发 |
| 核验不符 | 已受理但回读与预期不一致，转人工处置 |

- 审批编号派生写入的幂等键。同键异参数应被来源拒绝（MOM-MCP README 记载 `IDEMPOTENCY_CONFLICT`）。
- 核验：每种动作声明等待窗口（虚拟分钟）和重试次数；窗口内回读一致才算已核验，超窗仍不一致记“核验不符”（decisions/018）。
- 人决策期间世界时钟不自动停（decisions/020）。
- 不做自动补偿或回滚。需要撤销时作为新方案重走审批（CH-P7）。
- 仅人的浏览器凭证可触发 Execute；Agent 工具面只暴露只读通道（SIM_WORLD_FRAMEWORK“控制权”）。

## 决策留痕与数据一致性

**决策记录**（CH-G3）：路由、规则判定、模板选择、推荐、主动提醒、记忆写入统一写入主库 `decision_log`：`decision_id`、`kind`、输入摘要（不含正文）、规则 / 模型 / 提示词版本、候选集、选中项、时间；人的后续反应（采纳、驳回、纠正）和业务结果以引用方式回填。`route_logs` 为 `kind=route` 的视图。

**人的决策记录**（decisions/017，PRODUCT §3）：人批准、驳回、搁置、忽略、裁决冲突时，在模式库写入 `kind=human_decision`（与批准、动作账本同一事务，decisions/032），含案例与方案版本、动作参数、展示给人的证据与数据引用、候选及排序、冲突项、选择、人写明的依据、决策时的世界时钟与现实时间，事后结果以引用回填。用途是后期微调模型（decisions/021），受 CH-G1、CH-G2 约束：微调产出须经用户确认后启用，不用于评估或排名员工。依据为“必选原因类别 + 自由文本”。

**决策依据的原因类别**（decisions/021、030）：人的每次决定先选一个原因类别，再写一句话。类别按决定类型分两组：批准一组，驳回、搁置、忽略一组；每组都有"其他"，选"其他"时文字必填。保证覆盖的办法：①"其他"兜底，任何情况都能记；②统计"其他"的占比，某组超过一成（暂定，需校准）或同类文字反复出现时，系统提出新增类别的建议，经用户确认后启用（PRODUCT CH-G1）；③类别带版本，旧记录保留当时的类别，不回改，保证训练数据可比；④AI 可根据文字建议归哪一类，但须人确认。初始清单：批准——风险与安全优先、交期与客户优先、损失更小、资源可用、按既定流程、数据可信、其他；驳回、搁置、忽略——怀疑是误报或数据不可信、现在不是时机（等计划停机）、有更好的方案（AI 没列出）、影响太大（交期或成本）、资源不足（备件或人手）、已有人处理、其他。

**多库一致性**（decisions/032）：主库与各模式库是两个文件，WAL 模式下跨文件提交不保证是一个整体（SQLite 官方文档），所以**一次业务动作只写一个库**。批准、动作账本、案例状态、人的决策记录都在模式库，同一事务写完；主库的消息里案例卡只存 `case_id`，打开时从模式库读。会话行留在主库并带模式归属标记；业务对象、业务记忆、布局、提醒预算在模式库（见“桌面与业务模式”）。只有“通知类”跨库事件（如刷新卡片）走各库内的 outbox：待发事件与业务写入同一事务落库，再异步投递，消费方按事件 ID 幂等；丢了最坏是界面晚刷新。

## 分析口径管理

依据 PRODUCT CH-P10（decisions/031）。一类分析从起草到可被调用，经过：

1. AI 起草口径说明：问什么、公式、数据来源、分组方式。
2. 用户确认。
3. 编码 Agent 写成代码，口径带版本号。
4. 独立审查：审查者不是写代码的一方（CH-P4），对照口径说明和样例数据核对。
5. 登记进分析目录，之后才能被调用。

改口径等于新版本，旧结果保留旧版本号。模型只能选用已登记的分析；找不到时输出缺口报告并提出新口径建议，不现场计算。

## 连接器标准

依据 PRODUCT CH-G4（decisions/033）。外部系统只经符合标准的连接器接入；World Adapter 是第一个连接器。6 条要求、World Adapter 现状和逐步补齐计划见 [CONNECTOR_STANDARD.md](registers/CONNECTOR_STANDARD.md)。协议默认 MCP，Agent 接入走 ACP/A2A。

## 概念词表

依据 decisions/034、041。固定词表是“AI 拆出的需求”和“能力目录”之间的桥：AI 只能选词表里的概念，程序做集合比较，判定具备、部分具备、缺失。不自建大本体，名称对照 ISO 22400 与 ISA-95，与 World Adapter 的本体与映射共用一份。M1 只收 12 个概念，见 [CONCEPT_VOCAB.md](registers/CONCEPT_VOCAB.md)，新增须用户确认。

## 图表能力卡

依据 PRODUCT CH-P10（decisions/035）。

- **白名单 = 已登记的图表能力卡。** 一张卡写明：图类型 ID 与版本、需要的数据形状、可绑定的分析（带口径版本）、必带三项标注（口径版本号、数据时间窗、“仿真”标识）、渲染组件、深浅色与可读性要求。登记经独立审查（同分析口径流程，decisions/031）。
- **强要求：模型只能指定“画哪种图、用哪个数据”，图里的数字全部来自分析代码，模型不能填。** 程序对模型给出的指令做模式校验：图类型未登记、数据引用无效、出现模型自带数值，一律拒绝。
- M1 内置 7 种：设备矩阵、趋势线、帕累托图、条形图、热力矩阵、数字卡、表格。M2 加：产线流程图、价值流图、有/无对照图。
- 卡片的打包格式可以采用开放的 Agent Skills 格式（一个目录加 `SKILL.md`，见 https://agentskills.io/specification），好处是别的 Agent 也能发现；但技能文件只是文字，**真正的放行靠程序校验**。是否采用，见 OPEN_ISSUES A10。

## 非功能目标（起始值）

依据 decisions/036，M1 实测后调整：页面常规读取 ≤ 1 秒；仿真每虚拟分钟 AgentDeck 一侧处理 ≤ 20 毫秒（MOM-MCP 一侧预算约 41.7 毫秒，来自其 1,440 分钟 60 秒内提交的目标）；AI 回答速度不设硬指标。每天备份一次，保留 7 份，升级前再备份；用 SQLite 备份接口或 VACUUM INTO 对运行中的库做一致性快照；只备份不可再生数据（决策记录、批准、记忆、配置），仿真运行数据可由种子与快照重建。LLM 费用暂不设上限。

## 工程结构与数据

Rust 后端、React + TypeScript 前端、SQLite 持久化、HTTP API 与 SSE。桌面外壳是浏览器打开的本机网页，不做打包应用（decisions/008）。依赖方向 `server → runtime → agents → llm → core`，node 依赖 agents，observe 为共用日志模块；DES 为独立仿真内核。

主库保存 conversations、messages、tasks、events、route_logs、nodes、routing_feedback、agent_admission、admission_events，以及桌面审批、证据授权、提醒、记忆、草稿和内省数据。tasks 保存 parent_id、执行资料快照、路由、结果、审查及上下文。messages.card_json 保存卡片，确认凭证不进入模型历史。不同模式使用独立数据库。schema 自动升级；发现更新版本数据库时警告并限制新表写入。

主要 API：`/api/conversations`、`/api/conversations/{id}/messages`、`/api/tasks`、`/api/tasks/{id}/{cancel|approve|review-verdict}`、`/api/events`、`/api/agents`、`/api/agents/{catalog|probe|diagnose|config|proposals}`、`/api/nodes`、`/api/diagnostics`；其他能力按 `/api/capabilities`、`/api/admission`、`/api/introspection`、`/api/desktop`、`/api/mom`、`/api/world` 分组。错误统一返回说明与错误码。

## 可观测性与质量

控制台、按日 JSONL 日志及诊断 API 共用事件规范。固定字段 event、code、conv_id、task_id、agent_id、node_id、elapsed_ms；最近 500 条 WARN/ERROR 保留内存，诊断返回最近 100 条问题及模型、节点、执行组状态。文件日志失败降级到控制台和内存，不阻止启动。资料、撤回、身份与外发事件仅记录必要元信息，不记正文。
