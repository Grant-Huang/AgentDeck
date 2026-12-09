//! 图表能力卡：图表白名单（工单 13，依据 decisions/035 与 DESIGN“图表能力卡”）。
//!
//! 只有登记了“图表能力卡”的图才能渲染，登记即白名单；未登记的图类型一律拒绝。
//! 强要求（decisions/035）：模型只能指定“画哪种图、用哪个数据”，图里所有数字都来自
//! 分析代码——渲染指令里只要出现模型自带的数值，就整体拒绝，不部分采纳。
//! 卡片格式是否采用 Agent Skills 打包待定（OPEN_ISSUES A10），但“是否允许画”由这里的
//! 程序校验决定，不靠提示文字。
//!
//! M1 内置 7 种图（设备矩阵、趋势线、帕累托图、条形图、热力矩阵、数字卡、表格），
//! 但按工单拆分逐张登记：本工单只登记“数字卡”，其余随各自工单追加（未登记即拒绝）。

use crate::features::analysis::catalog;

/// 一张已登记的图表能力卡。
pub struct ChartCard {
    /// 图类型标识（白名单的键；蛇形命名，全局唯一）
    pub type_id: &'static str,
    /// 卡片版本
    pub version: &'static str,
    /// 中文名（页面上显示）
    pub name: &'static str,
    /// 可绑定的分析编号（带口径版本的分析目录条目，见 catalog.rs）
    pub bound_analyses: &'static [&'static str],
    /// 必带的三项标注（decisions/035）：口径版本号、数据时间窗、“仿真”标识
    pub required_annotations: [&'static str; 3],
}

/// 已登记的图表能力卡（当前白名单）。
pub const CHART_CARDS: &[ChartCard] = &[ChartCard {
    type_id: "number_card",
    version: "v1",
    name: "数字卡",
    bound_analyses: &["production_achievement"],
    required_annotations: ["caliber_version", "window", "simulated"],
}];

/// 按图类型查找白名单；未登记的图类型查不到，调用方据此拒绝。
pub fn find(type_id: &str) -> Option<&'static ChartCard> {
    CHART_CARDS.iter().find(|c| c.type_id == type_id)
}

/// 一条渲染指令：画哪种图、用哪个数据。模型只能给出这两个字段。
pub struct RenderInstruction<'a> {
    pub chart_type: &'a str,
    pub data_ref: &'a str,
    /// 模型自带的数值。必须恒为 None；一旦出现就整体拒绝（decisions/035）。
    pub model_values: Option<&'static serde_json::Value>,
}

/// 拒绝原因（说明文字给到调用方，不静默修正）。
#[derive(Debug, PartialEq, Eq)]
pub enum Reject {
    /// 图类型未登记
    UnknownChart,
    /// 数据引用无效：指向的分析没有登记
    DataRefNotRegistered,
    /// 出现模型自带数值：图里的数字只能来自分析代码
    ModelProvidedValues,
}

/// 校验一条渲染指令；通过才允许渲染。
pub fn validate(inst: &RenderInstruction) -> Result<(), Reject> {
    let Some(card) = find(inst.chart_type) else {
        return Err(Reject::UnknownChart);
    };
    let Some(analysis) = catalog::find(inst.data_ref) else {
        return Err(Reject::DataRefNotRegistered);
    };
    if !card.bound_analyses.contains(&analysis.id) {
        return Err(Reject::DataRefNotRegistered);
    }
    if inst.model_values.is_some() {
        return Err(Reject::ModelProvidedValues);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 数字卡已登记且可绑定产量达成率() {
        let card = find("number_card").expect("数字卡应已登记");
        assert_eq!(card.name, "数字卡");
        // 三项标注齐全（decisions/035）
        assert_eq!(
            card.required_annotations,
            ["caliber_version", "window", "simulated"]
        );
        let ok = validate(&RenderInstruction {
            chart_type: "number_card",
            data_ref: "production_achievement",
            model_values: None,
        });
        assert_eq!(ok, Ok(()));
    }

    #[test]
    fn 未登记的图类型被拒绝() {
        // M1 规划了 7 种，但本工单只登记数字卡；其余未登记
        for t in ["pareto", "trend", "bar", "heatmap", "matrix", "table"] {
            let r = validate(&RenderInstruction {
                chart_type: t,
                data_ref: "production_achievement",
                model_values: None,
            });
            assert_eq!(r, Err(Reject::UnknownChart), "图类型 {t} 未登记却放行");
        }
    }

    #[test]
    fn 数据引用无效被拒绝() {
        // 指向未登记的分析
        let r = validate(&RenderInstruction {
            chart_type: "number_card",
            data_ref: "oee",
            model_values: None,
        });
        assert_eq!(r, Err(Reject::DataRefNotRegistered));
        // 指向已登记、但卡片没绑定绑不上的分析（这里没有第二种分析，用不存在目录项的 id）
        let r = validate(&RenderInstruction {
            chart_type: "number_card",
            data_ref: "not_in_catalog",
            model_values: None,
        });
        assert_eq!(r, Err(Reject::DataRefNotRegistered));
    }

    #[test]
    fn 模型自带数值被整体拒绝() {
        let values = serde_json::json!({ "ratio": 100.0 });
        // 静态借用：测试里构造一个 'static 值
        let leaked: &'static serde_json::Value = Box::leak(Box::new(values));
        let r = validate(&RenderInstruction {
            chart_type: "number_card",
            data_ref: "production_achievement",
            model_values: Some(leaked),
        });
        assert_eq!(r, Err(Reject::ModelProvidedValues));
    }

    #[test]
    fn 图类型标识唯一且蛇形命名() {
        let mut seen = std::collections::BTreeSet::new();
        for c in CHART_CARDS {
            assert!(
                c.type_id
                    .chars()
                    .all(|ch| ch.is_ascii_lowercase() || ch == '_'),
                "图类型 {} 应为蛇形命名",
                c.type_id
            );
            assert!(seen.insert(c.type_id), "图类型重复：{}", c.type_id);
            assert!(c.version.starts_with('v'), "卡片要带版本号");
            for b in c.bound_analyses {
                assert!(
                    catalog::find(b).is_some(),
                    "卡片 {} 绑定的分析 {} 未登记",
                    c.type_id,
                    b
                );
            }
        }
    }
}
