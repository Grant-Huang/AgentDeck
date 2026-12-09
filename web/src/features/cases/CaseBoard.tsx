// 案例看板：唯一业务看板，按级别与剩余时限排序（排序由服务端保证，工单 06）。
// 超时的案例标红并写“已超时”字样（不只靠颜色，对色弱用户友好）；
// 超时**不自动决定**——批准、驳回、搁置、忽略是后续工单的事，这里只展示。
// 案例 5 秒刷新一次：世界在跑，新案例会陆续出现；“打开案例看详情”是工单 07 的事。
import { useEffect, useState } from "react";
import { ApiFailure } from "../../api/client";
import {
  getCases,
  levelStyle,
  occurredText,
  remainingText,
  type CasesData,
} from "./casesApi";

export function CaseBoard() {
  const [data, setData] = useState<CasesData | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    const load = () =>
      getCases()
        .then((d) => alive && setData(d))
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

  if (error) return <p data-testid="case-error">案例看板不可用（{error}）</p>;
  if (!data) return <p data-testid="case-loading">案例看板加载中…</p>;

  return (
    <section data-testid="case-board" style={{ margin: "8px 0" }}>
      <strong>案例看板</strong>
      {data.cases.length === 0 ? (
        <p data-testid="case-empty">还没有案例</p>
      ) : (
        <ul style={{ listStyle: "none", padding: 0, margin: "6px 0" }}>
          {data.cases.map((c) => {
            const lv = levelStyle(c.level);
            const overdue = c.overdue === true;
            return (
              <li
                key={c.case_id}
                data-testid="case-row"
                data-level={c.level}
                data-overdue={overdue}
                style={{
                  border: overdue ? "2px solid #d64545" : "1px solid #d9dde1",
                  marginBottom: 6,
                  padding: "4px 8px",
                  background: overdue ? "#fdeaea" : undefined,
                }}
              >
                <span
                  data-testid="case-level"
                  style={{ background: lv.color, color: "#fff", padding: "0 6px", marginRight: 6 }}
                >
                  {lv.label}
                </span>
                <strong>{c.case_id}</strong>
                <span style={{ margin: "0 6px" }}>
                  {c.object}：{c.reason}
                </span>
                <span style={{ fontSize: 12, color: "#5b6770" }}>
                  发生于 {occurredText(c)}　{remainingText(c)}
                </span>
                {overdue ? (
                  <span data-testid="case-overdue" style={{ color: "#d64545", marginLeft: 6 }}>
                    已超时（等待人工决定）
                  </span>
                ) : null}
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
