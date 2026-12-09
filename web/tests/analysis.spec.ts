import { expect, test } from "@playwright/test";

// 产量达成率数字卡的浏览器测试（工单 13）。
// 假定 `make smoke` 已启动整套服务。覆盖：卡片渲染、三项标注（口径版本/时间窗/仿真）、
// Mock 明确标出；加载中 / 分母为 0 显示“—” / 数据源不可用三种画面。
const PASS = "browser-test-passphrase";
const ORIGIN = "http://127.0.0.1:5173";

test.use({ viewport: { width: 1280, height: 720 } });

/** 登录：与 devices.spec.ts 一样，先等口令设好，再用接口登录。 */
async function loginViaApi(page: import("@playwright/test").Page) {
  const headers = { origin: ORIGIN };
  let configured = false;
  for (let i = 0; i < 20 && !configured; i++) {
    const status = (await page.request.get("/api/auth/status").then((r) => r.json())) as {
      data?: { configured?: boolean };
    };
    configured = Boolean(status.data?.configured);
    if (!configured) await page.waitForTimeout(500);
  }
  const path = configured ? "/api/auth/login" : "/api/auth/setup";
  const resp = await page.request.post(path, { data: { passphrase: PASS }, headers });
  if (!resp.ok()) {
    const login = await page.request.post("/api/auth/login", { data: { passphrase: PASS }, headers });
    expect(login.ok(), "登录失败").toBeTruthy();
  }
}

test("数字卡渲染并带口径版本、时间窗、仿真三项标注", async ({ page }) => {
  await loginViaApi(page);
  await page.goto("/");

  const card = page.getByTestId("analysis-card");
  await expect(card).toBeVisible();
  // 三项标注缺一不可（decisions/035）
  await expect(page.getByTestId("achievement-caliber")).toContainText("口径 v1.0");
  await expect(page.getByTestId("achievement-window")).toContainText("时间窗 第");
  await expect(page.getByTestId("achievement-simulated")).toHaveText("仿真");
  // 数值来自分析代码：有数时是百分比（一位小数）；仿真刚起步时窗内没有已完工工单，
  // 显示“—”（分母为 0 不算 0% 也不算 100%，决策 051）——两种都是合法画面
  const value = page.getByTestId("achievement-value").or(page.getByTestId("analysis-empty"));
  await expect(value).toHaveText(/^-?\d+\.\d%$|^—$/);
  // 工单明细目前是 Mock，必须明确标出（徽章 testid 带卡片前缀，避免和设备矩阵的重名）
  await expect(page.getByTestId("analysis-mock-badge")).toContainText("模拟数据");
  await expect(page.getByTestId("analysis-mock-badge")).toContainText("R1");
  // 说明里写明局限（决策 051）：在制不进分子分母
  await expect(card).toContainText("在制工单不进分子分母");
});

test("加载中、分母为 0、数据源不可用三种画面", async ({ page }) => {
  await loginViaApi(page);

  // 加载中：让接口一直不返回
  await page.route("**/api/analysis/production-achievement", () => new Promise(() => {}));
  await page.goto("/");
  await expect(page.getByTestId("analysis-loading")).toContainText("加载");
  await page.unroute("**/api/analysis/production-achievement");

  // 分母为 0：接口成功但没有数值，显示“—”
  await page.route("**/api/analysis/production-achievement", (route) =>
    route.fulfill({
      json: {
        status: "success",
        data: {
          analysis_id: "production_achievement",
          caliber_version: "v1.0",
          simulated: true,
          window: { from_minute: 0, to_minute: 100, from_label: "第1天 0:00", to_label: "第1天 1:40" },
          value: null,
          display: "—",
          notes: [],
          source: { work_orders: "mock", clock: "readonly_channel" },
          mocks: [{ id: "work_order_detail", what: "工单明细", mom_mcp: "R1" }],
        },
      },
    }),
  );
  await page.goto("/");
  await expect(page.getByTestId("analysis-empty")).toHaveText("—");
  await page.unroute("**/api/analysis/production-achievement");

  // 数据源不可用：统一错误码（与 03 一致），页面其余部分照常
  await page.route("**/api/analysis/production-achievement", (route) =>
    route.fulfill({
      status: 503,
      json: { status: "error", code: "E_WORLD_UNAVAILABLE", message: "仿真世界来源不可用" },
    }),
  );
  await page.goto("/");
  await expect(page.getByTestId("analysis-error")).toContainText("E_WORLD_UNAVAILABLE");
  await expect(page.getByTestId("desktop-home")).toBeVisible();
});
