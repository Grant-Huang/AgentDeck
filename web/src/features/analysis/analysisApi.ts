// 运营分析的接口调用：类型来自契约（schema.d.ts），只有读取。
// 数字全部来自服务端的分析代码（口径 v1.0，决策 051）；界面不做任何计算，只显示。
import { apiGet } from "../../api/client";
import type { components } from "../../api/schema";

export type AchievementData =
  components["schemas"]["AchievementResponse"]["data"];
export type AnalysisCatalogData =
  components["schemas"]["AnalysisCatalogResponse"]["data"];
export type ChartCardsData = components["schemas"]["ChartCardsResponse"]["data"];

/** 读产量达成率数字卡的数据；失败时抛 ApiFailure（带统一错误码）。 */
export async function getProductionAchievement(): Promise<AchievementData> {
  const resp = await apiGet<components["schemas"]["AchievementResponse"]>(
    "/api/analysis/production-achievement",
  );
  return resp.data;
}

/** 读分析目录（已登记的分析清单）。 */
export async function getAnalysisCatalog(): Promise<AnalysisCatalogData> {
  const resp = await apiGet<components["schemas"]["AnalysisCatalogResponse"]>(
    "/api/analysis/catalog",
  );
  return resp.data;
}

/** 读图表能力卡白名单。 */
export async function getChartCards(): Promise<ChartCardsData> {
  const resp = await apiGet<components["schemas"]["ChartCardsResponse"]>(
    "/api/analysis/chart-cards",
  );
  return resp.data;
}
