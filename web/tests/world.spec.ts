import { execFileSync } from "node:child_process";
import { existsSync, statSync } from "node:fs";
import { expect, test } from "@playwright/test";

// 世界时钟的浏览器冒烟测试（工单 03）。
// 假定 `make smoke` 已用全新数据目录启动整套服务，并接入了真实的 MOM-MCP 只读通道（种子 42）。
// 重点证明两件事：1) 页面上的仿真标识、世界时钟、调速比例可见且只读；
// 2) 读数来自真实只读通道，而不是夹具——环境里确有绑定了运行的 MOM-MCP 只读进程，
//    且它的运行库真实存在。
const PASS = "browser-test-passphrase";
const ORIGIN = "http://127.0.0.1:5173";

test.use({ viewport: { width: 1280, height: 720 } });

/**
 * 用接口登录（比点界面更稳）。
 * 注意：auth.spec.ts 要测“首次使用”，口令必须由它来设置，所以这里先轮询等它设好，
 * 一直没设好（例如单独跑本文件）才由我们自己设置。做法与 chat.spec.ts 一致。
 */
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
    // 极少数情况：等待期间被别人抢先设置，改走登录
    const login = await page.request.post("/api/auth/login", { data: { passphrase: PASS }, headers });
    expect(login.ok(), "登录失败").toBeTruthy();
  }
}

test("首页顶部显示仿真标识、世界时钟与调速比例，且只读", async ({ page }) => {
  await loginViaApi(page);
  await page.goto("/");

  await expect(page.getByTestId("sim-badge")).toHaveText("仿真");
  // 刚启动的 W-A 运行在第 0 分钟：第 1 天 00:00
  await expect(page.getByTestId("world-clock")).toContainText("第 1 天 00:00");
  // 没有配置宿主调度比例：必须显示“未知”，不能是 1 倍
  await expect(page.getByTestId("speed-ratio")).toContainText("未知");
  await expect(page.getByTestId("world-error")).toHaveCount(0);

  // 只读：世界条里没有任何可点击或可输入的控件
  const controls = page.getByTestId("world-bar").locator("button, input, select, textarea, a");
  await expect(controls).toHaveCount(0);
});

test("读数来自真实只读通道而不是夹具", async ({ page }) => {
  await loginViaApi(page);
  const clock = await page.request.get("/api/world/clock").then((r) => r.json());
  expect(clock.status).toBe("success");

  // 证据 1：确有一个 MOM-MCP 只读进程，绑定了某个运行（--world-read-run）
  const pids = execFileSync("pgrep", ["-f", "--", "--world-read-run"]).toString().trim();
  expect(pids.length).toBeGreaterThan(0);

  // 证据 2：冒烟环境的 MOM-MCP 运行库真实存在且非空（由真实 MOM-MCP 创建，不是仓库里的夹具）
  const db = "../.tmp/smoke-data/mom/runs.sqlite";
  expect(existsSync(db)).toBeTruthy();
  expect(statSync(db).size).toBeGreaterThan(0);

  // 世界能力目录里登记了这项读能力
  const caps = await page.request.get("/api/world/capabilities").then((r) => r.json());
  expect(caps.data.capabilities[0].id).toBe("world.clock");
});
