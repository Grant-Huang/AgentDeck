# M4 模板编排设计

**范围**：并行任务模板与研究报告固定流程的设计、模板生命周期（ROADMAP M4 目标 4）。系统总体架构见 DESIGN。

## 工具循环与模板编排

General 通过结构化 action（tool_call / final）循环调用工具。研究报告采用固定流程：结构化大纲（1–5 章，每章 1–2 查询）→ 去重并行检索 → 并行写章 → 按序汇合、真实链接与摘要。全部检索失败则失败；过半章节成功才算完成，缺章明确标记，不编造补齐。默认检索上限 6、写章并发 3。

能串行完成的工作交给单 Agent；只有独立长分支才使用注册模板并行，不允许模型现场生成 DAG。Router 仅选择 template_id、deliverable、slots_ok；未命中、字段不符或 slots_ok=no 时退回单 Agent。

模板注册时校验无环、能力匹配、分支不超过槽位、上下游字段闭合。模板声明 required_slots、branches（id、capability、serial_steps、output_required）及 join；分支内部步骤由 Agent 串行执行。首批模板为 quote、stop_line、release。

分支统一返回 `{branch_id, status, missing, payload}`；status 为 ok / missing / failed。ok 必须包含且仅包含声明字段，其他状态 payload 为空。汇合覆盖全部分支，缺席标记 missing，禁止其他分支代填；join 按声明落盘，原子去重。Composer 仅依据汇合结果交付。

## 模板生命周期

注册表是运行时唯一权威：`{template_id, version, source, template_json, promoted_at, evidence_ref}`。source 为 builtin 或 data_collection；版本不覆盖，旧版本保留。现有任务只存 template_id，运行时解析最近可执行版本，历史按注册时间追溯。

目标流程：Data Collection 发布快照 → RelOS 关系强化、置信度与人工审核 → Executable 晋升校验 → 注册 → Router 匹配 → 用户确认匹配卡 → 执行。匹配卡显示模板版本、来源、分支交付物与槽位缺口；拒绝退回单 Agent，每任务独立确认。执行缺口、缺字段、拒绝原因与反复失败边只回流候选池；不得自动晋升或修改线上模板。RelOS 关系不作为运行时执行边。本节整体属后续范围，首期不实现。
