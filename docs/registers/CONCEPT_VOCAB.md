# 概念词表（M1，草案 v0）

依据 decisions/041。AI 拆解任务时只能从本表选概念；程序用它与能力目录比较，判定具备、部分具备、缺失。M1 只收下列 12 个，其余按需求增加，新增须你确认。

“对标条目”一栏已按公开可查的原文逐条核对并经确认（2026-12-08，bot-0 代用户确认，见 issue #14 评论）。核对依据：ISO 22400-2:2014 官方预览（第 3 章缩写表、第 5 章元素定义）、KPIML（MESA 的 ISO 22400 XML 实现，Ferrer et al., Machines 2018）、ISA-95 官方 XML 实现 B2MML（MESA 官方仓库，V07 schema，逐字段核对）。仍标“待核对”的项需要付费标准原文（ISO 22400-1 的状态与损失分类、ISO 22400-2 第 6 章完整 KPI 清单），等用户提供后再核，不猜填。“MOM-MCP 对应”只填 M1_SCENARIOS 已出现的工具，其余“待核实”。

| ID | 概念 | 白话定义 | 单位 | 对标条目 | MOM-MCP 对应 |
|---|---|---|---|---|---|
| C01 | 设备状态区间 | 一台设备在一段时间内处于哪种状态（运行、空闲、待料、堵塞、故障、维修、换型、计划停机） | 状态 + 起止分钟 | ISO 22400-2 §5.2 工作单元时间模型（POT 计划作业时间、PBT 计划占用时间、OPT 运行时间、NOT 净运行时间、ADOT 实际停机时间等的时间区间关系）；ISA-95 部分对应：SegmentState（请求状态枚举）、ResponseState（响应状态枚举）。ISO 22400-1 的状态分类待核对 | 待 #759/#760 |
| C02 | 停机原因 | 设备没在运行时，归到哪个原因 | 类别 | ISO 22400-2 损失元素：PL 生产损失、OL 其他损失、STL 存储与运输损失；技术/组织损失分类属 ISO 22400-1，待核对。ISA-95：ReasonType 通用代码字段，无预定义分类（原因树需自定义） | 待 #760 |
| C03 | 标准节拍 | 做一件理论上要多久 | 分钟/件 | ISO 22400-2 §5.1.2.5 PRI（单件计划运行时间，定义即“生产一个数量单位的计划时间”）；ISA-95 无直接对应 | 缺口（R7 已提需求） |
| C04 | 计划产出 | 工单计划做多少 | 件 | ISO 22400-2 POQ（计划工单量）；ISA-95 Part 2 生产计划对象模型 OperationsSchedule / OpSegmentRequirement（数量在 SegmentParameter、MaterialRequirement 的 Quantity） | `list_work_orders`、`get_work_order` |
| C05 | 合格产出 | 实际做出且合格的数量 | 件 | ISO 22400-2 GQ（合格数量）、PQ（产出量）；标准 KPI Quality Ratio = GQ ÷ PQ。ISA-95 Part 2 生产绩效对象模型 OpSegmentResponse（时间点与状态），数量在各资源实际类型上（如 OpMaterialActualType.Quantity，MaterialUse 区分消耗/产出）；合格判定走 Part 3 检验结果或批次 Disposition | `get_work_order`、`reconcile_work_order` |
| C06 | 工单交期 | 工单要求的完成时间 | 虚拟分钟 | ISA-95 Part 2 OpSegmentRequirement.LatestEndTime（最晚结束时间）；ISO 22400 无对应时点元素（POET/AOET 是时长），待核对 | 待核实 |
| C07 | 工单完工时间 | 工单实际完成的时间 | 虚拟分钟 | ISA-95 Part 2 OpSegmentResponse.ActualEndTime + SegmentState = Completed；ISO 22400 对应时长元素 AOET（实际订单执行时间），时点元素待核对 | 待核实 |
| C08 | 检验记录 | 每次检验的批次、结果、数量 | 条 | ISA-95 Part 3 质量检验对象模型 TestSpecification（含 TestSampleSize、TestSpecificationCriteria）/ TestResult（含 EvaluationDate、EvaluatedCriterionResult、PropertyMeasurement），对应 B2MML OperationsTest.xsd；ISO 22400 只有数量口径元素（GP/IP/GQ/SQ/RQ），无检验过程对象 | `list_inspections` |
| C09 | 在制数量 | 车间里已开工未完工的数量 | 件 | ISO 22400-2 WIP（在制库存，§5.5 物流元素）；ISA-95 部分对应：MaterialLot（Quantity + Disposition + SpatialDefinition）表达车间内批次 | `get_wip` |
| C10 | 批次库存 | 各批次现有库存量 | 件 | ISA-95 Part 2 Material 对象模型 MaterialLot（Quantity、Status、Disposition、StorageLocation、MaterialSubLot）；ISO 22400-2 §5.5 物流元素 RMI（原材料库存）、FGI（成品库存）、CI（耗材库存） | `get_stock_balance`、`list_lots` |
| C11 | 换型事件 | 一次换型的起止及前后零件 | 事件 | ISO 22400-2 §5.1.2.3 PUST（计划单元换型时间）/ §5.1.3.10 AUST（实际单元换型时间）；前后零件无直接条目，待核对；ISA-95 无专门对象（可用一次 OpSegmentResponse 表达） | 待“排程与资源”切片 |
| C12 | 排队长度 | 某工作中心等着加工的工序数 | 个 | 无直接对应（两本标准都没有“队列长度”条目；最近：ISO 22400-2 §5.1.3.7 AQT 实际排队时间——是时长不是队列条数）；ISA-95 无对应 | `list_dispatch_queue`（只看当前） |

匹配规则（程序执行）：所需概念的字段全在目录里 = 具备；部分在 = 部分具备；都不在 = 缺失；再比较颗粒度、更新频率、历史时长。词表里没有的概念一律判“缺失”并提示“需要新增概念”。
