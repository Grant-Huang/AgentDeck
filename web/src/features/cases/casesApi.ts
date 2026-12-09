// 案例的接口调用：类型来自契约（schema.d.ts），只有读取——
// 建案只由服务端的引擎做，页面没有任何“手工建案/改案例”的入口（工单 06）。
import { apiGet } from "../../api/client";
import type { components } from "../../api/schema";

export type CaseDto = components["schemas"]["CaseDto"];
export type CasesData = components["schemas"]["CasesResponse"]["data"];

/** 读待决定案例列表（服务端已按级别、剩余时限排好序）。失败时抛 ApiFailure（带统一错误码）。 */
export async function getCases(): Promise<CasesData> {
  const resp = await apiGet<components["schemas"]["CasesResponse"]>("/api/cases");
  return resp.data;
}

/** 级别的显示名与颜色。级别只表示严重度（decisions/005）；颜色之外还写 P0～P3 字样。 */
export const LEVEL_STYLES: Record<number, { label: string; color: string }> = {
  0: { label: "P0", color: "#a41414" }, // 紧急：人身安全、全车间停产、质量已流出
  1: { label: "P1", color: "#d64545" }, // 高：瓶颈机床故障、急单将超期
  2: { label: "P2", color: "#e6b422" }, // 中：预警、缺料、换型超时
  3: { label: "P3", color: "#3b82c4" }, // 低：一般事项
};

/** 取级别样式；遇到超出 P0～P3 的值用中性灰，不静默当作某一级。 */
export function levelStyle(level: number): { label: string; color: string } {
  return LEVEL_STYLES[level] ?? { label: `L${level}`, color: "#5b6770" };
}

/** 剩余时限的人话：还剩 X 分钟；负数（已超时）写“超时 X 分钟”。 */
export function remainingText(caseRow: CaseDto): string {
  if (caseRow.remaining_minutes === null || caseRow.remaining_minutes === undefined) return "剩余时限未知";
  const m = caseRow.remaining_minutes;
  return m >= 0 ? `剩余 ${m} 分钟` : `已超时 ${-m} 分钟`;
}

/** 发生时间的人话：第 X 天 HH:MM（世界时钟的换算由服务端给出）。 */
export function occurredText(caseRow: CaseDto): string {
  const o = caseRow.occurred;
  const hh = String(o.hour).padStart(2, "0");
  const mm = String(o.minute_of_hour).padStart(2, "0");
  return `第 ${o.day} 天 ${hh}:${mm}`;
}
