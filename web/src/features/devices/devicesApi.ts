// 设备矩阵的接口调用与显示规则：类型来自契约（schema.d.ts），只有读取。
import { apiGet } from "../../api/client";
import type { components } from "../../api/schema";

export type DevicesData = components["schemas"]["DevicesResponse"]["data"];

/** 读设备矩阵；失败时抛 ApiFailure（带统一错误码）。 */
export async function getDevices(): Promise<DevicesData> {
  const resp = await apiGet<components["schemas"]["DevicesResponse"]>("/api/devices");
  return resp.data;
}

/**
 * 8 种状态的颜色（标识与服务端图例一致）。
 * 颜色之外还会显示状态中文名，不只靠颜色区分（对色弱用户友好）。
 */
export const STATE_COLORS: Record<string, string> = {
  running: "#2e9e4f", // 运行：绿
  idle: "#b8c2cc", // 空闲：灰
  starved: "#e6b422", // 待料：黄
  blocked: "#e07b39", // 堵塞：橙
  fault: "#d64545", // 故障：红
  repair: "#8e5bd6", // 维修：紫
  changeover: "#3b82c4", // 换型：蓝
  planned_stop: "#5b6770", // 计划停机：深灰
};

/** 取状态颜色；遇到未登记的新状态用中性色，不静默当作“运行”。 */
export function stateColor(state: string): string {
  return STATE_COLORS[state] ?? "#ffffff";
}
