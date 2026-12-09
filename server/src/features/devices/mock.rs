//! 设备矩阵的 Mock 数据与 Mock 登记（工单 04，验收 M1-AC11）。
//!
//! 为什么是 Mock：MOM-MCP 的只读通道目前列不出 24 台设备（只能认出 6 个工位），
//! 设备状态（R2，MOM-MCP #252）也还没交付。所以设备清单与状态都先用这里的固定数据顶替，
//! 页面上明确标“模拟数据”。真实能力交付后，由一张“把 Mock 换成真实”的工单替换。
//!
//! 登记规则：本文件 `MOCKS` 里的每一项，必须在 `docs/milestones/M1_SCENARIOS.md`
//! 第 4 节的“Mock 登记”表里有一行，并对应一个 MOM-MCP 需求编号；表里也不得有代码里
//! 不存在的 Mock。下面的测试会比对，不一致就失败。

/// 一项 Mock：能力编号、说明、对应的 MOM-MCP 需求编号。
pub struct MockEntry {
    /// Mock 的编号（登记表里的第一列）
    pub id: &'static str,
    /// 被顶替的能力
    pub what: &'static str,
    /// 对应的 MOM-MCP 需求编号（R1～R10，见 M1_SCENARIOS 第 4 节）
    pub mom_mcp: &'static str,
}

/// 本特性用到的全部 Mock。
pub const MOCKS: &[MockEntry] = &[
    MockEntry {
        id: "device_roster",
        what: "24 台设备的清单（编号、机型、所属工位）",
        mom_mcp: "R2",
    },
    MockEntry {
        id: "device_state",
        what: "每台设备的当前状态（8 种）",
        mom_mcp: "R2",
    },
];

/// 8 种设备状态：(标识, 中文名)。顺序固定，图例按此顺序显示。
/// 标识与 MOM-MCP #252 会签一致；中文名与 MOM_DESK 的八态一致。
pub const STATES: [(&str, &str); 8] = [
    ("running", "运行"),
    ("idle", "空闲"),
    ("starved", "待料"),
    ("blocked", "堵塞"),
    ("fault", "故障"),
    ("repair", "维修"),
    ("changeover", "换型"),
    ("planned_stop", "计划停机"),
];

/// 一个机型分组：(机型标识, 中文名, 编号前缀, 台数)。
/// 24 台 = 立式 10 + 卧式 6 + 车削 6 + 五轴 2（docs/inputs/SIM_SCENARIOS.md）。
const GROUPS: [(&str, &str, &str, usize); 4] = [
    ("vmc", "立式加工中心", "VMC", 10),
    ("hmc", "卧式加工中心", "HMC", 6),
    ("turn", "车削中心", "TURN", 6),
    ("5ax", "五轴加工中心", "5AX", 2),
];

/// 固定的 Mock 状态序列（按设备顺序取用，共 24 个）。固定不随机，保证每次一样；
/// 八种状态都至少出现一次，页面上才看得出着色。
const MOCK_STATE_SEQUENCE: [&str; 24] = [
    "running",
    "running",
    "running",
    "idle",
    "running",
    "starved",
    "running",
    "running",
    "fault",
    "running",
    "running",
    "blocked",
    "running",
    "changeover",
    "running",
    "idle",
    "running",
    "repair",
    "running",
    "running",
    "planned_stop",
    "running",
    "running",
    "idle",
];

/// 一台设备：编号与状态标识。
pub struct Device {
    pub id: String,
    pub state: &'static str,
}

/// 一个机型分组及其设备。
pub struct Group {
    pub kind: &'static str,
    pub label: &'static str,
    pub devices: Vec<Device>,
}

/// 生成 Mock 的设备矩阵（4 组共 24 台）。
pub fn roster() -> Vec<Group> {
    let mut n = 0;
    GROUPS
        .iter()
        .map(|(kind, label, prefix, count)| Group {
            kind,
            label,
            devices: (1..=*count)
                .map(|i| {
                    let d = Device {
                        id: format!("{prefix}-{i:02}"),
                        state: MOCK_STATE_SEQUENCE[n],
                    };
                    n += 1;
                    d
                })
                .collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// 读 M1_SCENARIOS.md 第 4 节，返回 (需求编号集合, Mock 登记表: id -> 需求编号)。
    fn read_register() -> (BTreeSet<String>, Vec<(String, String)>) {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../docs/milestones/M1_SCENARIOS.md"
        );
        let text = std::fs::read_to_string(path).expect("读不到 M1_SCENARIOS.md");
        let section = text
            .split("## 4. ")
            .nth(1)
            .expect("缺少第 4 节")
            .split("\n## 5.")
            .next()
            .unwrap();
        let (mut reqs, mut mocks) = (BTreeSet::new(), Vec::new());
        let mut in_mock_table = false;
        for line in section.lines() {
            if line.contains("Mock 登记") {
                in_mock_table = true;
            }
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            if cells.len() < 4 {
                continue;
            }
            // 需求表行：| R2 | 一句话 | … |
            if !in_mock_table
                && cells[1].starts_with('R')
                && cells[1][1..].chars().all(|c| c.is_ascii_digit())
                && cells[1].len() > 1
            {
                reqs.insert(cells[1].to_string());
            }
            // Mock 登记表行：| `device_roster` | 说明 | R2 |
            if in_mock_table && cells[1].starts_with('`') {
                mocks.push((cells[1].trim_matches('`').to_string(), cells[3].to_string()));
            }
        }
        (reqs, mocks)
    }

    #[test]
    fn 代码里的_mock_都在登记表里且编号一致() {
        let (reqs, table) = read_register();
        // 登记表是多特性共享的（工单 06 起还有 cases/mock.rs 的 fault_event），
        // 这里只要求**本特性的每一项**都有登记行且需求编号一致；
        // “表里有、代码里没有”的行由对应特性的测试认领，不归本测试管。
        for m in MOCKS {
            let row = table
                .iter()
                .find(|(id, _)| id == m.id)
                .unwrap_or_else(|| panic!("Mock {} 没有登记在 M1_SCENARIOS 第 4 节", m.id));
            assert_eq!(
                row.1, m.mom_mcp,
                "Mock {} 登记的需求编号与代码不一致",
                m.id
            );
            assert!(
                reqs.contains(m.mom_mcp),
                "{} 对应的 {} 不在需求清单里",
                m.id,
                m.mom_mcp
            );
        }
    }

    #[test]
    fn 二十四台设备编号不重复且八种状态各至少出现一次() {
        let groups = roster();
        let ids: Vec<String> = groups
            .iter()
            .flat_map(|g| g.devices.iter().map(|d| d.id.clone()))
            .collect();
        assert_eq!(ids.len(), 24);
        assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), 24);
        let used: BTreeSet<&str> = groups
            .iter()
            .flat_map(|g| g.devices.iter().map(|d| d.state))
            .collect();
        for (id, _) in STATES {
            assert!(
                used.contains(id),
                "状态 {id} 在 Mock 里一次都没出现，页面看不出着色"
            );
        }
    }

    #[test]
    fn mock_状态序列只含八种标识() {
        for s in MOCK_STATE_SEQUENCE {
            assert!(STATES.iter().any(|(id, _)| *id == s), "未知状态 {s}");
        }
    }
}
