// 首页顶部的世界条：“仿真”标识、世界时钟、调速比例。
// 全部只读：这里没有任何按钮或输入，控制世界属于后台命令（后续工单），不在页面上。
// 来源不可用时只在本条里显示明确状态与错误码，页面其余部分照常。
import { useEffect, useState } from "react";
import { ApiFailure } from "../../api/client";
import { formatAlignment, formatSpeed, getWorldClock, pad2, type WorldClock } from "./worldApi";

/** 轮询间隔（毫秒）：世界时钟随调度推进，隔几秒刷新一次即可。 */
const REFRESH_MS = 5000;

export function WorldClockBar() {
  const [clock, setClock] = useState<WorldClock | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    const load = () =>
      getWorldClock()
        .then((c) => {
          if (!alive) return;
          setClock(c);
          setError(null);
        })
        .catch((e: unknown) => {
          if (!alive) return;
          setClock(null); // 来源不可用时不留旧读数，避免把过期时间当成现在
          setError(e instanceof ApiFailure ? `${e.code}：${e.message}` : String(e));
        });
    load();
    const timer = setInterval(load, REFRESH_MS);
    return () => {
      alive = false;
      clearInterval(timer);
    };
  }, []);

  return (
    <div
      data-testid="world-bar"
      style={{
        position: "sticky",
        top: 0,
        display: "flex",
        gap: 16,
        alignItems: "center",
        padding: "8px 12px",
        background: "#fff7e0",
        borderBottom: "1px solid #e0c97a",
      }}
    >
      {/* 仿真标识：只要接入的是仿真世界就一直显示；来源不可用时也提示这里是仿真桌面 */}
      <strong data-testid="sim-badge">仿真</strong>
      {clock ? (
        <>
          <span data-testid="world-clock">
            世界时钟：第 {clock.clock.day} 天 {pad2(clock.clock.hour)}:{pad2(clock.clock.minute_of_hour)}
          </span>
          <span data-testid="speed-ratio">调速比例：{formatSpeed(clock.speed_ratio)}</span>
          <span data-testid="alignment">{formatAlignment(clock.alignment)}</span>
        </>
      ) : null}
      {error ? <span data-testid="world-error">世界来源不可用（{error}）</span> : null}
      {!clock && !error ? <span>读取世界时钟中…</span> : null}
    </div>
  );
}
