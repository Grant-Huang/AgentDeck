// “为你关注”：首页固定栏目（不可删除）。收录标准（MOM_DESK 首页栏目）：
// P0、待批准、安全质量风险、超期、助理提醒。工单 06 阶段能出现的只有
// P0 级案例和已超期的案例（“待批准”从工单 08 起、其余更晚）——过滤条件按
// 最终口径写全，现阶段其余条件自然过滤不出任何案例。
// 列表排序沿用案例看板（级别优先、同级剩余时限升序，服务端保证）。
// 5 秒刷新一次；“打开案例”是工单 07 的事，这里先只展示。
import { useEffect, useState } from "react";
import { ApiFailure } from "../../api/client";
import { getCases, levelStyle, remainingText, type CasesData } from "./casesApi";

/** “为你关注”的收录条件（decisions/028：超时不自动决定，只提醒人来看）。 */
export function needsAttention(c: CasesData["cases"][number]): boolean {
  return c.level === 0 || c.overdue === true;
}

export function FollowList() {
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

  if (error) return <p data-testid="follow-error">“为你关注”不可用（{error}）</p>;
  if (!data) return <p data-testid="follow-loading">“为你关注”加载中…</p>;

  const items = data.cases.filter(needsAttention);
  return (
    <section data-testid="follow-list" style={{ margin: "8px 0" }}>
      <strong>为你关注</strong>
      {items.length === 0 ? (
        <p data-testid="follow-empty">暂无需要你关注的案例</p>
      ) : (
        <ul style={{ listStyle: "none", padding: 0, margin: "6px 0" }}>
          {items.map((c) => {
            const lv = levelStyle(c.level);
            return (
              <li key={c.case_id} data-testid="follow-item" style={{ marginBottom: 4 }}>
                <span
                  style={{ background: lv.color, color: "#fff", padding: "0 6px", marginRight: 6 }}
                >
                  {lv.label}
                </span>
                <strong>{c.case_id}</strong>
                <span style={{ margin: "0 6px" }}>
                  {c.object}：{c.reason}
                </span>
                <span style={{ fontSize: 12, color: "#d64545" }}>{remainingText(c)}</span>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
