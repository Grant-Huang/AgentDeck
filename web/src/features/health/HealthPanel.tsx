// 健康面板：显示服务端版本与两个数据库的版本（数据真实来自数据库）。
import { useEffect, useState } from "react";
import { apiGet, ApiFailure, type HealthResponse } from "../../api/client";

export function HealthPanel() {
  const [health, setHealth] = useState<HealthResponse["data"] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    apiGet<HealthResponse>("/api/health")
      .then((r) => setHealth(r.data))
      .catch((e: unknown) =>
        setError(e instanceof ApiFailure ? `${e.code}：${e.message}` : String(e)),
      );
  }, []);

  if (error) return <p data-testid="health-error">连接失败：{error}</p>;
  if (!health) return <p>加载中…</p>;
  return (
    <ul data-testid="health">
      <li data-testid="server-version">服务端版本：{health.server_version}</li>
      <li data-testid="core-db">
        核心库（{health.core_db.kind}）版本：{health.core_db.version}
      </li>
      <li data-testid="mode-db">
        模式库（{health.mode_db.kind}）版本：{health.mode_db.version}
      </li>
    </ul>
  );
}
