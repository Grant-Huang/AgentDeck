// 厂况栏的设备矩阵：24 台设备按机型分组，每台按状态着色（工单 04）。
// 全部只读。三种非正常画面都有明确文字：加载中、空、数据源不可用（带统一错误码，
// 与 03 的世界时钟一致），页面其余部分不受影响。
// 目前设备清单与状态都是 Mock，必须明确标出“模拟数据”。
import { useEffect, useState } from "react";
import { ApiFailure } from "../../api/client";
import { getDevices, stateColor, type DevicesData } from "./devicesApi";

export function DeviceMatrix() {
  const [data, setData] = useState<DevicesData | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    getDevices()
      .then((d) => alive && setData(d))
      .catch((e: unknown) => {
        if (alive) setError(e instanceof ApiFailure ? `${e.code}：${e.message}` : String(e));
      });
    return () => {
      alive = false;
    };
  }, []);

  if (error) return <p data-testid="device-error">设备矩阵不可用（{error}）</p>;
  if (!data) return <p data-testid="device-loading">设备矩阵加载中…</p>;
  if (data.groups.length === 0) return <p data-testid="device-empty">没有设备</p>;

  const labelOf = Object.fromEntries(data.states.map((s) => [s.id, s.label]));
  const isMock = data.source.roster === "mock" || data.source.states === "mock";

  return (
    <section data-testid="device-matrix" style={{ margin: "8px 0" }}>
      <div style={{ display: "flex", gap: 12, alignItems: "center", flexWrap: "wrap" }}>
        <strong>设备矩阵</strong>
        {isMock ? (
          // 明确标出：这里的清单与状态不是真实读数，对应的 MOM-MCP 需求编号一并写出
          <span data-testid="mock-badge" style={{ background: "#fde68a", padding: "0 6px" }}>
            模拟数据（Mock，待 MOM-MCP {[...new Set(data.mocks.map((m) => m.mom_mcp))].join("、")} 交付）
          </span>
        ) : null}
        <span data-testid="state-legend" style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
          {data.states.map((s) => (
            <span key={s.id} data-testid="legend-item" style={{ fontSize: 12 }}>
              <span
                style={{
                  display: "inline-block",
                  width: 10,
                  height: 10,
                  background: stateColor(s.id),
                  marginRight: 3,
                }}
              />
              {s.label}
            </span>
          ))}
        </span>
      </div>
      {/* 四个机型分组横向排开，台数少，窗口本身不会因此出现滚动条 */}
      <div style={{ display: "flex", gap: 16, marginTop: 6, flexWrap: "wrap" }}>
        {data.groups.map((g) => (
          <div key={g.kind} data-testid="device-group">
            <div style={{ fontSize: 12 }}>
              {g.label}（{g.devices.length}）
            </div>
            <div style={{ display: "flex", gap: 3, flexWrap: "wrap", maxWidth: 260 }}>
              {g.devices.map((d) => (
                <span
                  key={d.id}
                  data-testid="device"
                  data-state={d.state}
                  title={`${d.id}：${labelOf[d.state] ?? d.state}`}
                  style={{
                    background: stateColor(d.state),
                    color: "#fff",
                    fontSize: 10,
                    padding: "1px 4px",
                    minWidth: 44,
                    textAlign: "center",
                  }}
                >
                  {d.id}
                </span>
              ))}
            </div>
          </div>
        ))}
      </div>
    </section>
  );
}
