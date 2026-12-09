//! 特性：运营分析（工单 13，风险 R2）。第一项：产量达成率数字卡。
//!
//! 接口（要求登录，全部只读）：
//! - `GET /api/analysis/catalog`                 分析目录：已登记的分析（编号、口径版本、所需概念）
//! - `GET /api/analysis/chart-cards`             图表能力卡：已登记的图类型（白名单）
//! - `GET /api/analysis/production-achievement`  产量达成率数字卡的数据
//!
//! 原则（PRODUCT CH-P10、decisions/031/035）：
//! - 数字由固定代码算出（`calibers.rs`，口径 v1.0 经决策 051 确认），模型调用次数为 0；
//!   本特性对模型调用组件零依赖，模块底部有测试自动验证。
//! - 只服务分析目录里登记过的分析；图表只在能力卡白名单内渲染，卡上必带三项标注
//!   （口径版本、数据时间窗、“仿真”）。
//! - 工单明细目前是 Mock（`mock.rs`，MOM-MCP R1/#257 交付前），回包里 `source` 与
//!   `mocks` 明确说明；来源不可用与 03 一致（`E_WORLD_UNAVAILABLE`）；
//!   与来源账对账不一致时拒绝出数（`E_ANALYSIS_RECONCILE`）。

pub mod calibers;
pub mod catalog;
pub mod chart;
pub mod mock;

use crate::app::AppState;
use crate::error::{ApiError, ErrorCode};
use crate::features::auth::guard;
use crate::features::world;
use axum::extract::State;
use axum::middleware::from_fn;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{json, Value};
use std::sync::Arc;

/// 本特性的路由；由 `features::router` 追加一行挂载。
pub fn routes() -> Router<Arc<AppState>> {
    let protected = Router::new()
        .route("/api/analysis/catalog", get(analysis_catalog))
        .route("/api/analysis/chart-cards", get(chart_cards))
        .route(
            "/api/analysis/production-achievement",
            get(production_achievement),
        )
        .route("/api/analysis/{id}", get(analysis_by_id))
        .route_layer(from_fn(guard::require_login));
    Router::new().merge(protected)
}

async fn analysis_catalog() -> Json<Value> {
    let list: Vec<Value> = catalog::ANALYSES
        .iter()
        .map(|a| {
            json!({
                "id": a.id,
                "name": a.name,
                "caliber_version": a.caliber_version,
                "concepts": a.concepts,
                "decision": a.decision,
            })
        })
        .collect();
    Json(json!({"status": "success", "data": {"analyses": list}}))
}

async fn chart_cards() -> Json<Value> {
    let list: Vec<Value> = chart::CHART_CARDS
        .iter()
        .map(|c| {
            json!({
                "type_id": c.type_id,
                "version": c.version,
                "name": c.name,
                "bound_analyses": c.bound_analyses,
                "required_annotations": c.required_annotations,
            })
        })
        .collect();
    Json(json!({"status": "success", "data": {"cards": list}}))
}

/// 按编号调用已登记的分析；未登记的一律拒绝（工单 13 验收项）。
/// 已登记但本工单还没实现的，如实说明，不现场计算。
async fn analysis_by_id(
    State(state): State<Arc<AppState>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<Value>, ApiError> {
    let Some(entry) = catalog::find(&id) else {
        return Err(ApiError::new(
            ErrorCode::AnalysisNotRegistered,
            format!("分析 {id} 没有登记进分析目录，拒绝调用"),
        ));
    };
    match entry.id {
        "production_achievement" => production_achievement(State(state)).await,
        other => Err(ApiError::new(
            ErrorCode::BadRequest,
            format!("分析 {other} 已登记但还没有实现（随对应工单交付）"),
        )),
    }
}

/// 产量达成率数字卡的数据（口径 v1.0，决策 051）。
async fn production_achievement(State(state): State<Arc<AppState>>) -> Result<Json<Value>, ApiError> {
    // 白名单自检：数字卡必须已登记且绑定本分析，才允许出数（decisions/035）
    chart::validate(&chart::RenderInstruction {
        chart_type: "number_card",
        data_ref: "production_achievement",
        model_values: None,
    })
    .map_err(|r| {
        ApiError::new(
            ErrorCode::ChartNotRegistered,
            format!("图表能力卡校验未通过：{r:?}"),
        )
    })?;

    // 时间窗：仿真当天 0 点 → 当前仿真时刻（决策 051 第 4 条）。来源不可用与 03 同一错误码。
    let (now, _scenario, _version) = state
        .world
        .read_clock()
        .await
        .map_err(|reason| ApiError::new(ErrorCode::WorldUnavailable, format!("仿真世界来源不可用：{reason}")))?;
    let from = now / 1440 * 1440;
    let to = now;

    // 固定代码计算 + 与来源账对账；对不上就不出数（M1-AC07）
    let stats = calibers::achievement_v1(&mock::orders(), from, to);
    let ledger = mock::ledger(from, to);
    if (stats.orders, stats.planned, stats.good) != ledger {
        return Err(ApiError::new(
            ErrorCode::AnalysisReconcile,
            "统计与来源账对账不一致，拒绝出数（数据可能不完整或统计实现走样）",
        ));
    }

    let (from_day, _, _) = world::day_clock(from);
    let (to_day, to_h, to_m) = world::day_clock(to);
    let (value, display) = match stats.ratio_tenths {
        // 分母为 0：显示“—”，不算 0% 也不算 100%（决策 051 第 5 条）
        None => (Value::Null, "—".to_string()),
        Some(tenths) => (
            json!({
                "orders": stats.orders,
                "planned": stats.planned,
                "good": stats.good,
                // 恒为一位小数（tenths/10 的整数与小数部分），如 96.7
                "ratio_percent": tenths as f64 / 10.0,
            }),
            format!("{}.{:01}%", tenths / 10, tenths % 10),
        ),
    };
    Ok(Json(json!({
        "status": "success",
        "data": {
            "analysis_id": "production_achievement",
            "caliber_version": "v1.0",
            // 仿真标识：数字来自仿真世界（连接器标准第 6 条）
            "simulated": true,
            "window": {
                "from_minute": from,
                "to_minute": to,
                "from_label": format!("第{from_day}天 0:00"),
                "to_label": format!("第{to_day}天 {to_h}:{to_m:02}"),
            },
            "value": value,
            "display": display,
            "notes": [
                "由代码计算，模型不参与",
                "在制工单不进分子分母；拖期影响由准时交付率呈现",
                "返工件复检合格才计入（M1 暂无返工事实，暂不启用）",
            ],
            // 数据来源：工单明细目前是 Mock，时钟读真实只读通道
            "source": {"work_orders": "mock", "clock": "readonly_channel"},
            "mocks": mock::MOCKS.iter().map(|m| json!({"id": m.id, "what": m.what, "mom_mcp": m.mom_mcp})).collect::<Vec<_>>(),
        }
    })))
}

#[cfg(test)]
mod tests {
    /// 分析模块不得依赖任何模型调用组件（工单 13 验收项；PRODUCT CH-P10）。
    /// 模型调用只存在于 chat 特性的模型客户端；这里扫本特性各源文件**测试模块之前**
    /// 的正式代码（下面的测试自身必然要写出禁词字面量，不能算数）——
    /// 靠依赖检查自动验证，不靠自觉。
    #[test]
    fn 分析模块不引用模型调用组件() {
        // 禁词用拼接写出，避免这行代码本身被别的扫描误伤
        let banned = [
            format!("features::{}", "chat"),  // 模型客户端所在特性
            format!("{}{}", "l", "lm"),       // 任何大模型相关命名
            format!("{}{}", "model", "_client"), // 模型客户端
            "openai".to_string(),             // 云端模型接口
            format!("AGENTDECK{}", "_MODEL"), // 模型环境变量（密钥与地址）
        ];
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/features/analysis");
        let mut files = 0;
        let mut stack = vec![std::path::PathBuf::from(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("读不到 analysis 目录").flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let text = std::fs::read_to_string(&p).expect("读不到源文件");
                    // 只扫测试模块之前的正式代码
                    let code = text.split("#[cfg(test)]").next().unwrap_or(&text);
                    for t in &banned {
                        assert!(
                            !code.contains(t.as_str()),
                            "分析模块的 {} 引用了模型调用相关符号 “{t}”（PRODUCT CH-P10：分析不调用模型）",
                            p.display()
                        );
                    }
                }
            }
        }
        assert!(files >= 4, "应扫描到至少 4 个源文件，实际 {files}");
    }
}
