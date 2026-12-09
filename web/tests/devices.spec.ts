import { expect, test } from "@playwright/test";

// 设备矩阵的浏览器测试（工单 04）。
// 假定 `make smoke` 已启动整套服务（含 03 的真实只读通道）。
// 覆盖：24 台按机型分组、8 种状态着色（图例）、Mock 明确标出；
// 空 / 加载中 / 数据源不可用三种画面；窗口本身不滚动、输入框占位始终可见。
const PASS = "browser-test-passphrase";
const ORIGIN = "http://127.0.0.1:5173";

test.use({ viewport: { width: 1280, height: 720 } });

/** 登录：与 world.spec.ts 一样，先等 auth.spec 设好口令，再用接口登录。 */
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

test("24 台设备按机型分组、按状态着色，并明确标出 Mock", async ({ page }) => {
  await loginViaApi(page);
  await page.goto("/");

  await expect(page.getByTestId("device-matrix")).toBeVisible();
  // 四个机型分组，台数 10/6/6/2
  await expect(page.getByTestId("device-group")).toHaveCount(4);
  await expect(page.getByTestId("device-group").nth(0)).toContainText("立式加工中心");
  await expect(page.getByTestId("device-group").nth(0).getByTestId("device")).toHaveCount(10);
  await expect(page.getByTestId("device-group").nth(1).getByTestId("device")).toHaveCount(6);
  await expect(page.getByTestId("device-group").nth(2).getByTestId("device")).toHaveCount(6);
  await expect(page.getByTestId("device-group").nth(3).getByTestId("device")).toHaveCount(2);
  await expect(page.getByTestId("device")).toHaveCount(24);

  // 8 种状态的图例；每台设备带状态属性，且颜色按状态不同
  await expect(page.getByTestId("state-legend").getByTestId("legend-item")).toHaveCount(8);
  const states = await page.getByTestId("device").evaluateAll((els) =>
    els.map((e) => ({ s: e.getAttribute("data-state"), c: getComputedStyle(e).backgroundColor })),
  );
  expect(states.every((x) => x.s)).toBeTruthy();
  const colorByState = new Map<string, string>();
  for (const x of states) {
    const prev = colorByState.get(x.s!);
    if (prev) expect(prev, `同一状态颜色应一致：${x.s}`).toBe(x.c);
    colorByState.set(x.s!, x.c);
  }
  expect(new Set(colorByState.values()).size, "不同状态颜色应不同").toBe(colorByState.size);

  // Mock 明确标出
  await expect(page.getByTestId("mock-badge")).toContainText("模拟数据");
});

test("窗口本身不滚动，聊天输入框占位始终可见", async ({ page }) => {
  await loginViaApi(page);
  await page.goto("/");
  await expect(page.getByTestId("device")).toHaveCount(24);
  const noScroll = await page.evaluate(
    () => document.documentElement.scrollHeight <= window.innerHeight + 1,
  );
  expect(noScroll, "窗口本身不应出现滚动条").toBeTruthy();
  const input = page.getByPlaceholder("输入消息…");
  await expect(input).toBeVisible();
  const box = await input.boundingBox();
  expect(box && box.y + box.height <= 720).toBeTruthy();
});

test("加载中、空、数据源不可用三种画面", async ({ page }) => {
  await loginViaApi(page);

  // 加载中：让接口一直不返回
  await page.route("**/api/devices", () => new Promise(() => {}));
  await page.goto("/");
  await expect(page.getByTestId("device-loading")).toContainText("加载");
  await page.unroute("**/api/devices");

  // 空：接口成功但没有任何设备
  await page.route("**/api/devices", (route) =>
    route.fulfill({
      json: {
        status: "success",
        data: { source: { roster: "mock", states: "mock" }, mocks: [], states: [], groups: [] },
      },
    }),
  );
  await page.goto("/");
  await expect(page.getByTestId("device-empty")).toContainText("没有设备");
  await page.unroute("**/api/devices");

  // 数据源不可用：统一错误码，页面其余部分照常
  await page.route("**/api/devices", (route) =>
    route.fulfill({
      status: 503,
      json: { status: "error", code: "E_WORLD_UNAVAILABLE", message: "仿真世界来源不可用" },
    }),
  );
  await page.goto("/");
  await expect(page.getByTestId("device-error")).toContainText("E_WORLD_UNAVAILABLE");
  await expect(page.getByTestId("desktop-home")).toBeVisible();
});
