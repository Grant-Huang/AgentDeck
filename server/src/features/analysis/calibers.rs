//! 口径实现：产量达成率 v1.0（工单 13；口径经决策 051 确认，decisions/031 流程第 3 步）。
//!
//! 硬约束（M1-AC07、决策 051）：
//! - 固定代码计算，不调用任何模型；同样的数据算两次，结果逐位一致（纯整数运算，不用浮点累积）；
//! - 分子：时间窗内**已完工**工单的合格产出合计（报废不计；返工件复检合格才计入——
//!   M1 暂无返工事实，本条暂不启用，启用时升版本号）；
//! - 分母：同窗内已完工工单的计划量合计；在制不进分子分母（拖期影响由准时交付率呈现）；
//! - 分母为 0 不是 0% 也不是 100%，显示“—”；超 100% 不封顶。

/// 一张已完工工单（Mock 数据与将来的真实数据都用这个形状）。
pub struct WorkOrder {
    /// 工单编号
    pub id: &'static str,
    /// 计划数量（C04 计划产出）
    pub planned: u64,
    /// 检验合格数量（C05 合格产出；报废不计入）
    pub good: u64,
    /// 完工的世界分钟（第 0 分钟 = 第 1 天 00:00）
    pub completed_minute: u64,
}

/// 一个时间窗内已完工工单的汇总。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    /// 窗内已完工的工单数
    pub orders: u64,
    /// 计划产出合计（分母）
    pub planned: u64,
    /// 合格产出合计（分子）
    pub good: u64,
    /// 达成率，单位 0.1 个百分点（963 = 96.3%）。分母为 0 时是 None（显示“—”）。
    /// 用整数 `good*1000` 计算并四舍五入，避免浮点累积导致两次结果不一致。
    pub ratio_tenths: Option<u64>,
}

/// 计算产量达成率 v1.0：只统计“完工时间落在 [from, to]（含端点）”的已完工工单。
/// 纯函数：同样的输入永远得到同样的输出（M1-AC07 要求两次逐位一致）。
pub fn achievement_v1(orders: &[WorkOrder], from_minute: u64, to_minute: u64) -> Stats {
    let mut stats = Stats {
        orders: 0,
        planned: 0,
        good: 0,
        ratio_tenths: None,
    };
    for o in orders {
        // 时间窗内已完工的工单才进分子分母；在制与窗外的都不进（决策 051 第 2、3 条）
        if o.completed_minute < from_minute || o.completed_minute > to_minute {
            continue;
        }
        stats.orders += 1;
        stats.planned += o.planned;
        stats.good += o.good;
    }
    // 分母为 0：显示“—”，不算 0% 也不算 100%；超 100% 不封顶（决策 051 第 5 条）
    stats.ratio_tenths = if stats.planned == 0 {
        None
    } else {
        // 四舍五入到 0.1 个百分点：good/planned*1000，加半个分母再整除
        Some((stats.good * 1000 + stats.planned / 2) / stats.planned)
    };
    stats
}

#[cfg(test)]
mod tests {
    use super::*;

    fn orders() -> Vec<WorkOrder> {
        vec![
            WorkOrder { id: "T1", planned: 120, good: 112, completed_minute: 900 },  // 第 1 天：窗外
            WorkOrder { id: "T2", planned: 80, good: 80, completed_minute: 1500 },   // 第 2 天：窗外
            WorkOrder { id: "T3", planned: 200, good: 186, completed_minute: 3000 }, // 第 3 天：窗内
            WorkOrder { id: "T4", planned: 60, good: 64, completed_minute: 3600 },   // 第 3 天：窗内
            WorkOrder { id: "T5", planned: 150, good: 145, completed_minute: 4300 }, // 窗右端点：含
            WorkOrder { id: "T6", planned: 90, good: 90, completed_minute: 4400 },   // 未来：窗外
            WorkOrder { id: "T7", planned: 40, good: 40, completed_minute: 2880 },   // 窗左端点：含
        ]
    }

    #[test]
    fn 窗口只统计窗内已完工工单() {
        // 第 3 天 00:00 → 23:40（世界分钟 2880～4300）
        let s = achievement_v1(&orders(), 2880, 4300);
        assert_eq!(s.orders, 4, "T3/T4/T5/T7 在窗内，T1/T2/T6 不在");
        assert_eq!(s.planned, 450);
        assert_eq!(s.good, 435);
        assert_eq!(s.ratio_tenths, Some(967), "435/450 = 96.66…% 四舍五入到 96.7%");
    }

    #[test]
    fn 分母为零返回缺失而不是零或一百() {
        // 窗内没有任何已完工工单
        let s = achievement_v1(&orders(), 5000, 5001);
        assert_eq!(s.planned, 0);
        assert_eq!(s.ratio_tenths, None, "分母为 0 时必须是 None（显示“—”）");
        // 空数据同样
        let s = achievement_v1(&[], 0, u64::MAX);
        assert_eq!(s.ratio_tenths, None);
    }

    #[test]
    fn 超过一百不封顶() {
        let over = vec![WorkOrder { id: "T", planned: 10, good: 12, completed_minute: 5 }];
        let s = achievement_v1(&over, 0, 100);
        assert_eq!(s.ratio_tenths, Some(1200), "120% 是真实情况，不得封顶");
    }

    #[test]
    fn 同样的数据算两次逐位一致() {
        // M1-AC07：两次计算结果必须完全相同（结构体逐字段比较）
        let a = achievement_v1(&orders(), 2880, 4300);
        let b = achievement_v1(&orders(), 2880, 4300);
        assert_eq!(a, b);
        // 换一批顺序相同的数据再算一次：合计与顺序无关
        let mut shuffled = orders();
        shuffled.reverse();
        assert_eq!(achievement_v1(&shuffled, 2880, 4300), a);
    }

    #[test]
    fn 四舍五入用整数运算不靠浮点() {
        // 1/3 = 33.333…% → 33.3%；2/3 = 66.666…% → 66.7%
        let third = vec![WorkOrder { id: "T", planned: 3, good: 1, completed_minute: 0 }];
        assert_eq!(achievement_v1(&third, 0, 10).ratio_tenths, Some(333));
        let two = vec![WorkOrder { id: "T", planned: 3, good: 2, completed_minute: 0 }];
        assert_eq!(achievement_v1(&two, 0, 10).ratio_tenths, Some(667));
    }
}
