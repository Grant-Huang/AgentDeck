// 调用服务端的统一入口：类型来自契约生成的 schema.d.ts，错误统一转成 ApiFailure。
import type { components } from "./schema";

export type HealthResponse = components["schemas"]["HealthResponse"];
export type ErrorResponse = components["schemas"]["ErrorResponse"];

/** 接口失败：带错误码，界面据此显示说明。 */
export class ApiFailure extends Error {
  constructor(public code: string, message: string) {
    super(message);
  }
}

/** GET 请求并解析 JSON；非 2xx 时按统一错误格式抛出 ApiFailure。 */
export async function apiGet<T>(path: string): Promise<T> {
  const resp = await fetch(path);
  const body = await resp.json();
  if (!resp.ok) {
    const err = body as ErrorResponse;
    throw new ApiFailure(err.code, err.message);
  }
  return body as T;
}
