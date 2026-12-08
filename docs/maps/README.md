# 功能地图与体验地图（M1 起点，decisions/042）

- `feature-map.toml`：功能（`[[feature]]`）与验收用例（`[[case]]`）。用例引用功能、来源（ROADMAP 验收、M1_SCENARIOS 场景）、MOM-MCP 需求（功能的 `mom_mcp` 字段，R1–R10 见 MOM-MCP#248、M1_SCENARIOS 第 4 节）、测试层。
- 每个用例写明 `given`（前置）、`steps`（步骤）、`expect`（预期）、`layers`（测试层）、`mom_mcp`（依赖的 MOM-MCP 需求），缺任何一项校验即失败。用例细则为草案，待你逐条审。
- `experience-map.toml`：旅程（`[[journey]]`）与体验项（`[[screen]]`，每个画面带状态与检查规则）。体验项引用功能。
- ID：功能 `AD-Fxx`，体验 `AD-Xxx`，旅程 `AD-Jxx`，用例沿用 ROADMAP 的 `M1-ACxx` 与 M1_SCENARIOS 的场景号。
- `status`：`planned`（已登记、未实现）→ `implemented` → `verified`（有真实执行记录）。现在全部 `planned`，**没有任何测试存在**。
- 校验：`python3 scripts/check_maps.py`，检查引用是否存在、每个功能是否至少有一个用例、每个画面是否至少有一条检查规则。它只检查结构（T1），不证明功能正确。
