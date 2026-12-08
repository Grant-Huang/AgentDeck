# 连接器标准（草案 v0）

依据 PRODUCT CH-G4，决策见 decisions/033。**标准逐步明确**：每个里程碑补几条，每条配可执行的合规用例（先登记用例再实现）。术语见 [GLOSSARY](GLOSSARY.md)。

## 1. World Adapter 现在算不算“标准连接器”

算第一个，也是 M1 唯一的一个，但它的设计文档（[WORLD_ADAPTER_MES_INTEGRATION_DESIGN](../inputs/WORLD_ADAPTER_MES_INTEGRATION_DESIGN.md)）自己写明“状态为设计提案，首期验收针对单工单只读”。它已经讲清的是：员工身份和权限怎么对齐、Observe 与 Execute 两种语义、工单观察结果的统一格式、能力由世界声明、审计与撤权。它**没有**讲清：列表和趋势读取、写回、错误码、外发检查。M1 需要这些，所以要补。

## 2. 6 条要求与现状

| # | 要求 | World Adapter 文档现状 | 补齐时间 |
|---|---|---|---|
| 1 | 登记在能力目录：能读什么、能写什么、字段、频率、粒度、历史时长 | 有“能力由世界按来源实际支持情况声明”，字段清单在 MOM_DESK | M1：手工登记 W-A |
| 2 | 读通道和写通道分开，Agent 只拿得到读通道 | Observe / Execute 语义已有；Agent 工具面只读见 SIM_WORLD_FRAMEWORK“控制权”；MOM-MCP 已把只读与受信执行分成两个通道 | M1 |
| 3 | 往外发的内容先过外发守卫 | **未定义** | M2（decisions/013） |
| 4 | 错误统一转成 AgentDeck 错误码 | 只有“重新绑定、重新登录、访问拒绝”等类别，没有编码 | M1：登记到 ERROR_CODES |
| 5 | 每次调用留痕；写操作带幂等键和批准编号 | 审计已定义；写回的幂等、批准范围、回读复查列为“后续评审”；MOM-MCP 已有 `idempotency_key`、`authorization_ref` | M1（动作账本） |
| 6 | 声明世界类型（真实或仿真），界面可辨 | CH-P8 有原则；World Adapter 文档没写 | M1 |

另外，员工身份对齐（该文档“员工令牌和来源权限”）算作第 7 条，由真实来源接入（M4）时验收。

## 3. 合规用例（M1 先登记，名字待定）
每条要求至少一个正例和一个反例，例如要求 2：Agent 直接调用执行被拒绝（对应 ROADMAP M1 验收 4）；要求 6：连接器不声明世界类型，则拒绝绑定。登记在 [maps/feature-map.toml](../maps/feature-map.toml)。
