# bot-4：MOM-MCP 线

MOM-MCP 是独立的一条线，在 `Grant-Huang/MOM-MCP` 仓库里做。**先读它自己的 `AGENTS.md`、`DEV_STANDARD.md`，按它的规范**（功能地图、阶段分支、验收门槛、风险分级）做，不适用 AgentDeck 的工单格式。AgentDeck 的工单不改它，它也不改 AgentDeck。

## 第一项任务：回复 #248
[#248](https://github.com/Grant-Huang/MOM-MCP/pull/248) 是 AgentDeck 对 MOM-MCP 提出的设计要求（R1～R10）。文档末尾要求 MOM-MCP 一侧对每一项回复：**接受 / 需调整 / 不接受（附理由）**，以及预计在哪个派工里交付。

要做的事：
1. 读 #248 的文档，对照 MOM-MCP 现有设计与派工，逐项判断。
2. 对 R1～R10 各给出一条回复，写在 #248 的评论里。涉及共享契约的变化，按 MOM-MCP 的会签流程处理，不绕过。
3. 不确定、需要你拍板的项，明说“待用户确认”，不替你决定 MOM-MCP 的范围。
4. 不合并任何 PR；不改 AgentDeck。

## 之后的优先顺序（建议，按 AgentDeck 前 16 张工单的需要）
1. R10（只读发现）、R2（设备状态区间与原因）、R1（趋势读取）：AgentDeck 的 03、04 与后面的分析要用。
2. R3（部件预警与维修）、R6（干预可对照）、R9（预热分两档）。
3. R4（刀具与质量）、R5（排程与资源）、R7（补充字段）、R8（评估是否提供的写动作）。

前 16 张工单对 MOM-MCP 的依赖很轻（04 用 R2 的 Mock，03 在读不到时用 Mock），所以 bot-4 不阻塞 bot-1 到 bot-3。每交付一个 R，bot-0 会在 AgentDeck 里补一张“把 Mock 换成真实”的工单。

## 接口
两条线之间只通过 R 编号对接。AgentDeck 工单的 `mom_mcp` 字段写明依赖的 R 编号。
