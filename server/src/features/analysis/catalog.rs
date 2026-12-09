//! 分析目录（工单 13，依据 decisions/031 与 DESIGN“分析口径管理”）。
//!
//! 登记规则：一类分析只有在这里登记（编号、口径版本、所需概念、口径依据）之后
//! 才能被调用；找不到登记项一律拒绝（`E_ANALYSIS_NOT_REGISTERED`），不现场计算。
//! 口径必须先经用户确认并落成决策（decisions/031 流程第 1→2 步），编码通过独立
//! 审查后才算登记（第 3→5 步）；改口径等于新版本，旧结果保留旧版本号。
//!
//! 登记是代码常量：改它 = 提 PR 走独立审查（R2），和 decisions/035 的图表能力卡同一套办法。

/// 一项已登记的分析。
pub struct AnalysisEntry {
    /// 分析编号（接口里用；蛇形命名，全局唯一）
    pub id: &'static str,
    /// 中文名（页面上显示）
    pub name: &'static str,
    /// 口径版本（决策 051 确认的是 v1.0）
    pub caliber_version: &'static str,
    /// 所需概念，取自概念词表（docs/registers/CONCEPT_VOCAB.md，C01～C12）
    pub concepts: &'static [&'static str],
    /// 口径的确认依据（decisions/ 里的文件）
    pub decision: &'static str,
}

/// 分析目录。工单 13 登记第一项：产量达成率。
pub const ANALYSES: &[AnalysisEntry] = &[AnalysisEntry {
    id: "production_achievement",
    name: "产量达成率",
    caliber_version: "v1.0",
    concepts: &["C04", "C05"],
    decision: "decisions/2026-12-08-051-achievement-rate-caliber-v1.md",
}];

/// 按编号查找登记项；没有登记的分析返回 None，调用方必须拒绝。
pub fn find(id: &str) -> Option<&'static AnalysisEntry> {
    ANALYSES.iter().find(|a| a.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// 从概念词表读出全部概念编号（表格行形如 `| C04 | 计划产出 | … |`）。
    fn vocab_ids() -> BTreeSet<String> {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../docs/registers/CONCEPT_VOCAB.md"
        );
        let text = std::fs::read_to_string(path).expect("读不到 CONCEPT_VOCAB.md");
        let mut ids = BTreeSet::new();
        for line in text.lines() {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            if cells.len() > 2 && cells[1].starts_with('C') && cells[1].len() == 3 {
                ids.insert(cells[1].to_string());
            }
        }
        ids
    }

    #[test]
    fn 登记项所需概念都在词表里且编号唯一() {
        let vocab = vocab_ids();
        assert!(!vocab.is_empty(), "词表里没读到任何概念编号");
        let mut seen = BTreeSet::new();
        for a in ANALYSES {
            assert!(
                !a.id.is_empty() && a.id.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
                "分析编号 {id} 应为蛇形命名",
                id = a.id
            );
            assert!(seen.insert(a.id), "分析编号重复：{id}", id = a.id);
            assert!(
                a.caliber_version.starts_with('v'),
                "口径版本要带版本号（如 v1.0）"
            );
            assert!(!a.concepts.is_empty(), "分析 {id} 没写所需概念", id = a.id);
            for c in a.concepts {
                assert!(
                    vocab.contains(*c),
                    "分析 {id} 的概念 {c} 不在词表里",
                    id = a.id,
                    c = c
                );
            }
        }
    }

    #[test]
    fn 口径依据的决策文件真实存在() {
        for a in ANALYSES {
            let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../",);
            let path = format!("{path}{}", a.decision);
            assert!(
                std::path::Path::new(&path).is_file(),
                "分析 {id} 的口径依据 {p} 不存在：口径必须先经确认落成决策（decisions/031）",
                id = a.id,
                p = a.decision
            );
        }
    }

    #[test]
    fn 未登记的分析找不到() {
        assert!(find("production_achievement").is_some());
        assert!(find("oee").is_none(), "未登记的分析必须查不到，调用方据此拒绝");
    }
}
