// 登录相关的接口调用。类型来自契约生成的 schema.d.ts。
// 口令只放在请求体里发出，不写入任何存储、日志或页面状态之外的地方。
import type { components } from "../../api/schema";

export type AuthStatus = components["schemas"]["AuthStatusResponse"]["data"];
type ErrorResponse = components["schemas"]["ErrorResponse"];

/** 接口失败：带错误码，界面据此显示说明。 */
export class AuthError extends Error {
  constructor(
    public code: string,
    message: string,
  ) {
    super(message);
  }
}

// 发请求并按统一格式解析；浏览器会自动带上 Origin 与 HttpOnly cookie
async function call(path: string, method: "GET" | "POST", body?: unknown): Promise<AuthStatus> {
  const resp = await fetch(path, {
    method,
    headers: body === undefined ? undefined : { "Content-Type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const json = await resp.json();
  if (!resp.ok) {
    const err = json as ErrorResponse;
    throw new AuthError(err.code, err.message);
  }
  return (json as components["schemas"]["AuthStatusResponse"]).data;
}

export const getStatus = () => call("/api/auth/status", "GET");
export const setupPassphrase = (passphrase: string) =>
  call("/api/auth/setup", "POST", { passphrase });
export const login = (passphrase: string) => call("/api/auth/login", "POST", { passphrase });
export const logout = () => call("/api/auth/logout", "POST", {});
