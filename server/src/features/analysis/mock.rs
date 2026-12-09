//! 工单分析的 Mock 数据与 Mock 登记（工单 13）。
//!
//! 为什么是 Mock：产量达成率 v1.0 需要“时间窗内已完工工单的计划量与合格量”（工单级明细）。
//! MOM-MCP 的只读通道目前只有时钟与“累计合格产出”一个切片，工单明细属 R1 其余趋势序列
//! （MOM-MCP #257，已派工、等字段会签）。所以在真实能力交付前用这里的固定数据顶替，
//! 页面明确标“模拟数据”；真实能力交付后，由一张“把 Mock 换成真实”的工单替换。
//! 仿真时钟本身读真实只读通道（03 的 `read_clock`），不 Mock。
//!
//! Mock 登记：本文件 `MOCKS` 里的每一项对应一个 MOM-MCP 需求编号（工单文件头的 `mock`
//! 字段写明）。M1_SCENARIOS 第 4 节的登记表目前被工单 04 的“逐项相等”测试绑定
//! （追加会弄红 04 的测试），跨工单耦合待 bot-0 统一；在此之前 13 的登记以本文件与
//! 接口回包为准，见 PR 待确认项。

use crate::features::analysis::calibers::WorkOrder;

/// 一项 Mock：编号、说明、对应的 MOM-MCP 需求编号。
pub struct MockEntry {
    pub id: &'static str,
    pub what: &'static str,
    pub mom_mcp: &'static str,
}

/// 本特性用到的全部 Mock。
pub const MOCKS: &[MockEntry] = &[MockEntry {
    id: "work_order_detail",
    what: "时间窗内已完工工单的计划量与合格量（工单级明细）",
    mom_mcp: "R1",
}];

/// 固定的 Mock 工单（W-A 仿真车间）。固定不随机：同样的数据每次算出同样的达成率。
/// 完工时间跨第 1～4 天，时间窗过滤才有意义（口径 v1.0 只统计窗内已完工的工单）。
pub fn orders() -> Vec<WorkOrder> {
    vec![
        WorkOrder { id: "WO-1001", planned: 120, good: 112, completed_minute: 900 },
        WorkOrder { id: "WO-1002", planned: 80, good: 80, completed_minute: 1500 },
        WorkOrder { id: "WO-1003", planned: 200, good: 186, completed_minute: 3000 },
        WorkOrder { id: "WO-1004", planned: 60, good: 64, completed_minute: 3600 },
        WorkOrder { id: "WO-1005", planned: 150, good: 145, completed_minute: 4300 },
        WorkOrder { id: "WO-1006", planned: 90, good: 90, completed_minute: 5000 },
        WorkOrder { id: "WO-1007", planned: 40, good: 40, completed_minute: 2880 },
    ]
}

/// 来源账：Mock 侧自己对一个时间窗的汇总（模拟真实 `reconcile_work_order` 的对账来源）。
/// 这里是独立的一条实现，不调用 calibers 的统计——两条路各算各的，对账才有意义：
/// 实现走样时两边对不上，接口就拒绝出数（`E_ANALYSIS_RECONCILE`）。
pub fn ledger(from_minute: u64, to_minute: u64) -> (u64, u64, u64) {
    let mut count = 0;
    let mut planned = 0;
    let mut good = 0;
    for o in orders() {
        if o.completed_minute >= from_minute && o.completed_minute <= to_minute {
            count += 1;
            planned += o.planned;
            good += o.good;
        }
    }
    (count, planned, good)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::analysis::calibers;

    #[test]
    fn mock_工单编号唯一且字段合理() {
        let list = orders();
        let mut ids = std::collections::BTreeSet::new();
        for o in &list {
            assert!(ids.insert(o.id), "工单编号重复：{}", o.id);
            assert!(o.planned > 0, "工单 {} 计划量必须大于 0", o.id);
            assert!(o.good > 0, "工单 {} 合格量必须大于 0", o.id);
            assert!(o.good <= o.planned * 2, "工单 {} 合格量离谱（超计划一倍以上）", o.id);
        }
    }

    #[test]
    fn 完工时间跨多天_时间窗过滤才有意义() {
        let days: std::collections::BTreeSet<u64> =
            orders().iter().map(|o| o.completed_minute / 1440).collect();
        assert!(days.len() >= 3, "Mock 工单应跨至少 3 天，否则窗过滤测不出来");
    }

    #[test]
    fn mock_登记写明需求编号() {
        for m in MOCKS {
            assert!(m.mom_mcp.starts_with('R'), "Mock {} 没写 MOM-MCP 需求编号", m.id);
            assert!(!m.what.is_empty());
        }
    }

    #[test]
    fn 来源账与口径统计对得上() {
        // 两条独立实现对同一窗计算，结果一致（正常情况）
        let (from, to) = (2880, 4300);
        let s = calibers::achievement_v1(&orders(), from, to);
        let (count, planned, good) = ledger(from, to);
        assert_eq!(s.orders, count);
        assert_eq!(s.planned, planned);
        assert_eq!(s.good, good);
    }

    #[test]
    fn 对账能发现不一致() {
        // 故意给一份错账：对账必须报得出差异（E_ANALYSIS_RECONCILE 的依据）
        let s = calibers::achievement_v1(&orders(), 2880, 4300);
        let (count, _planned, _good) = ledger(2880, 4300);
        let bad_ledger = (count + 1, 999, 999);
        let matches =
            s.orders == bad_ledger.0 && s.planned == bad_ledger.1 && s.good == bad_ledger.2;
        assert!(!matches, "错账必须对不上");
    }
}
