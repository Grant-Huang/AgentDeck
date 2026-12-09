// 产量达成率数字卡（工单 13，专注页第一块分析图）。
// 图表能力卡 decisions/035 的三项标注缺一不可：口径版本、数据时间窗、“仿真”。
// 数字全部来自服务端的分析代码，界面不计算、不补数；工单明细是 Mock 时明确标“模拟数据”。
// 每 5 秒刷新一次（与 03 的世界时钟一致）；失败时只影响本卡，页面其余部分照常。
import { useEffect, useState } from "react";
import { ApiFailure } from "../../api/client";
import { getProductionAchievement, type AchievementData } from "./analysisApi";

const ANNOTATION: React.CSSProperties = {
  fontSize: 12,
  color: "#5b6770",
  background: "#f1f3f5",
  padding: "1px 6px",
};

export function AchievementCard() {
  const [data, setData] = useState<AchievementData | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    const load = () =>
      getProductionAchievement()
        .then((d) => {
          if (!alive) return;
          setData(d);
          setError(null);
        })
        .catch((e: unknown) => {
          if (alive) setError(e instanceof ApiFailure ? `${e.code}：${e.message}` : String(e));
        });
    load();
    const timer = setInterval(load, 5000);
    return () => {
      alive = false;
      clearInterval(timer);
    };
  }, []);

  if (error)
    return (
      <section data-testid="analysis-card-error" style={{ margin: "8px 0" }}>
        <strong>产量达成率</strong>
        <p data-testid="analysis-error">数字卡不可用（{error}）</p>
      </section>
    );
  if (!data)
    return (
      <section data-testid="analysis-card-loading" style={{ margin: "8px 0" }}>
        <strong>产量达成率</strong>
        <p data-testid="analysis-loading">数字卡加载中…</p>
      </section>
    );

  const isMock = data.source.work_orders === "mock";

  return (
    <section data-testid="analysis-card" style={{ margin: "8px 0" }}>
      <div style={{ display: "flex", gap: 12, alignItems: "center", flexWrap: "wrap" }}>
        <strong>产量达成率</strong>
        {isMock ? (
          // 明确标出：工单明细不是真实读数，对应的 MOM-MCP 需求编号一并写出
          <span data-testid="analysis-mock-badge" style={{ background: "#fde68a", padding: "0 6px" }}>
            模拟数据（Mock，待 MOM-MCP{" "}
            {[...new Set(data.mocks.map((m) => m.mom_mcp))].join("、")} 交付）
          </span>
        ) : null}
        {/* 三项标注（decisions/035）：口径版本、数据时间窗、“仿真” */}
        <span data-testid="achievement-caliber" style={ANNOTATION}>
          口径 {data.caliber_version}
        </span>
        <span data-testid="achievement-window" style={ANNOTATION}>
          时间窗 {data.window.from_label} – {data.window.to_label}
        </span>
        <span data-testid="achievement-simulated" style={ANNOTATION}>
          仿真
        </span>
      </div>
      {data.value === null || data.value === undefined ? (
        // 分母为 0：窗内没有已完工工单，显示“—”，不算 0% 也不算 100%（决策 051）
        <p data-testid="analysis-empty" style={{ fontSize: 28, margin: "4px 0" }}>
          {data.display}
        </p>
      ) : (
        <p data-testid="achievement-value" style={{ fontSize: 28, margin: "4px 0" }}>
          {data.display}
        </p>
      )}
      <ul style={{ fontSize: 12, color: "#5b6770", margin: "2px 0", paddingLeft: 18 }}>
        {(data.notes ?? []).map((n) => (
          <li key={n}>{n}</li>
        ))}
      </ul>
    </section>
  );
}
