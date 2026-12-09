//! 故障事件的 Mock 事件源（工单 06，验收 M1-AC11 的 Mock 登记 `fault_event`）。
//!
//! 为什么是 Mock：MOM-MCP 的 R3（部件预警、偶发故障、维修）还没交付，仿真不会自然
//! 产生故障。M1-AC01 的 given 允许“场景事件由固定种子的仿真运行或**登记过的 Mock
//! 事件源**产生”，所以故障事件先用这里的固定剧本顶替，对应需求编号 R3。
//! 真实能力交付后，由一张“把 Mock 换成真实”的工单替换并从登记表划掉。
//!
//! 登记规则（与 04 的 devices/mock.rs 一致）：本文件 `MOCKS` 里的每一项，必须在
//! `docs/milestones/M1_SCENARIOS.md` 第 4 节的“Mock 登记”表里有一行；表里也不得有
//! 代码里不存在的 Mock。下面的测试会比对，不一致就失败。
//!
//! 剧本是**固定**的（不随机）：同一场景、同一种子、每次一样，才能演示和测试。
//! - 第 3 分钟 VMC-01 故障：最早的案例；世界过了 123 分钟（3 + P1 时限 120）它先超时，
//!   页面能演示超时标红和“为你关注”；
//! - 第 30 分钟 HMC-02 故障：同级别第二个案例，验证同级按剩余时限（截止分钟）排序；
//! - 第 200 分钟 TURN-01 故障：第三个案例，验证列表长度与跨机型的对象。

use super::engine::{EventKind, WorldEvent};

/// 一项 Mock：编号、被顶替的能力、对应的 MOM-MCP 需求编号（登记表用）。
pub struct MockEntry {
    pub id: &'static str,
    pub what: &'static str,
    pub mom_mcp: &'static str,
}

/// 本特性用到的全部 Mock。
pub const MOCKS: &[MockEntry] = &[MockEntry {
    id: "fault_event",
    what: "机床偶发故障事件（A2 场景的事件源：固定剧本在第 3、30、200 虚拟分钟让 VMC-01、HMC-02、TURN-01 依次故障）",
    mom_mcp: "R3",
}];

/// 固定剧本：(世界分钟, 设备编号)。
pub const SCRIPT: &[(u64, &str)] = &[(3, "VMC-01"), (30, "HMC-02"), (200, "TURN-01")];

/// 某一虚拟分钟应产生的事件（每分钟最多一条；固定剧本里没有同分钟两条）。
pub fn events_for(world_minute: u64) -> Vec<WorldEvent> {
    SCRIPT
        .iter()
        .filter(|(m, _)| *m == world_minute)
        .map(|(m, device)| WorldEvent {
            source: "fault_event",
            // Mock 自己生成稳定的事件唯一 ID，走“世界:事件源:唯一 ID”这条幂等键
            event_id: Some(format!("mock-fault-{m}-{device}")),
            kind: EventKind::MachineFault,
            object: (*device).to_string(),
            occurred_minute: *m,
            detail: format!("{device} 故障停机（A2：偶发故障，Mock 事件源，R3 交付前顶替）"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// 读 M1_SCENARIOS.md 第 4 节，返回 (需求编号集合, Mock 登记表: id -> 需求编号)。
    /// 与 devices/mock.rs 的读法一致：两边各自比对各自的登记项。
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
            if !in_mock_table
                && cells[1].starts_with('R')
                && cells[1][1..].chars().all(|c| c.is_ascii_digit())
                && cells[1].len() > 1
            {
                reqs.insert(cells[1].to_string());
            }
            if in_mock_table && cells[1].starts_with('`') {
                mocks.push((cells[1].trim_matches('`').to_string(), cells[3].to_string()));
            }
        }
        (reqs, mocks)
    }

    #[test]
    fn 本特性的_mock_在登记表里且需求编号真实存在() {
        let (reqs, table) = read_register();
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
    fn 剧本按分钟产生事件_其他分钟为空() {
        assert_eq!(events_for(2).len(), 0);
        assert_eq!(events_for(3).len(), 1);
        assert_eq!(events_for(3)[0].object, "VMC-01");
        assert_eq!(events_for(30)[0].object, "HMC-02");
        assert_eq!(events_for(200)[0].object, "TURN-01");
        assert_eq!(events_for(201).len(), 0);
        // 事件唯一 ID 稳定：同一分钟重复调用结果一致（幂等键不漂移）
        assert_eq!(events_for(3)[0].event_id, events_for(3)[0].event_id);
    }

    #[test]
    fn 剧本分钟不重复() {
        let mut minutes: Vec<u64> = SCRIPT.iter().map(|(m, _)| *m).collect();
        minutes.sort();
        minutes.dedup();
        assert_eq!(minutes.len(), SCRIPT.len(), "剧本里同一分钟不能有两条事件");
    }
}
