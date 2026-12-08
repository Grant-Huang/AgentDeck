// 世界时钟的接口调用：类型来自契约（schema.d.ts），只有读取，没有任何写入。
import { apiGet } from "../../api/client";
import type { components } from "../../api/schema";

export type WorldClock = components["schemas"]["WorldClockResponse"]["data"];

/** 读世界时钟；失败时抛 ApiFailure（带统一错误码）。 */
export async function getWorldClock(): Promise<WorldClock> {
  const resp = await apiGet<components["schemas"]["WorldClockResponse"]>("/api/world/clock");
  return resp.data;
}

/** 两位补零，用于显示 “08:05”。 */
export function pad2(n: number): string {
  return String(n).padStart(2, "0");
}

/** 调速比例的显示文字：取不到就写“未知”，绝不写成 1 倍。 */
export function formatSpeed(ratio: number | null): string {
  return ratio === null ? "未知" : `${ratio} 虚拟分钟/秒`;
}

/** 指纹核对状态的显示文字；只有 aligned 才写“已对齐”。 */
export function formatAlignment(a: WorldClock["alignment"]): string {
  switch (a) {
    case "aligned":
      return "场景指纹：已对齐";
    case "fingerprint_missing":
      return "场景指纹：缺失（未对齐）";
    default:
      return "场景指纹：未核对";
  }
}
