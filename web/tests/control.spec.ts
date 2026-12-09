import { spawnSync } from "node:child_process";
import { expect, test } from "@playwright/test";

// 后台控制命令的浏览器联动测试（工单 05）。标签 @control：这些测试会改动共享的仿真世界
// （调速、启动、重置），所以 `make smoke` 把它们放在其他测试跑完之后单独一轮运行。
// 假定 make smoke 已启动整套服务（含真实 MOM-MCP 与后台管理套接字），并设置了
// AGENTDECK_CTL_BIN（命令行程序路径）。
// 证明：桌面本身没有控制入口，但命令行下达命令后，首页的时钟和调速比例随之变化。
const PASS = "browser-test-passphrase";
const ORIGIN = "http://127.0.0.1:5173";
const SMOKE_DATA = "../.tmp/smoke-data";

test.use({ viewport: { width: 1280, height: 720 } });

/** 登录：与其他测试一致，口令由 auth.spec 先设好，这里只登录（兜底才设置）。 */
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
  expect(resp.ok(), "登录失败").toBeTruthy();
}

/** 运行命令行程序，口令经标准输入；返回退出码和输出。没设置程序路径就明确失败。 */
function ctl(args: string[], pass = PASS) {
  const bin = process.env.AGENTDECK_CTL_BIN;
  if (!bin) throw new Error("请设置 AGENTDECK_CTL_BIN（make smoke 会设置）");
  const r = spawnSync(bin, ["--data-dir", SMOKE_DATA, ...args], { input: `${pass}\n`, encoding: "utf8" });
  return { code: r.status, out: r.stdout, err: r.stderr };
}

/** 接口里的世界分钟。 */
async function clockMinute(page: import("@playwright/test").Page): Promise<number> {
  const j = await page.request.get("/api/world/clock").then((r) => r.json());
  return j.data.clock.minute as number;
}

test("@control 命令行调速、启动后首页时钟推进，停止后停住，重置后回到起点", async ({ page }) => {
  await loginViaApi(page);
  await page.goto("/");
  await expect(page.getByTestId("world-clock")).toContainText("第 1 天 00:00");

  // 桌面本身没有任何控制入口
  const controls = page.getByTestId("world-bar").locator("button, input, select, textarea, a");
  await expect(controls).toHaveCount(0);

  // 错口令：被拒绝（退出码 2），世界不变
  const denied = ctl(["start"], "wrong-passphrase-123");
  expect(denied.code).toBe(2);
  expect(denied.err).toContain("E_CONTROL_DENIED");
  expect(await clockMinute(page)).toBe(0);

  // 调速（需确认，--yes 跳过询问；说明和待批准卡仍打印）→ 首页调速比例随之变化
  const speed = ctl(["speed", "600", "--yes"]);
  expect(speed.code, speed.err).toBe(0);
  expect(speed.out).toContain("待批准卡");
  await page.reload();
  await expect(page.getByTestId("speed-ratio")).toContainText("600");

  // 启动 → 首页时钟离开第 1 天 00:00 并继续推进
  expect(ctl(["start"]).code).toBe(0);
  await expect.poll(() => clockMinute(page), { timeout: 15000 }).toBeGreaterThan(0);
  await page.reload();
  await expect(page.getByTestId("world-clock")).not.toContainText("第 1 天 00:00");

  // 停止 → 时钟停住
  expect(ctl(["stop"]).code).toBe(0);
  await page.waitForTimeout(1500); // 等在途的一拍走完
  const frozen = await clockMinute(page);
  await page.waitForTimeout(2500);
  expect(await clockMinute(page)).toBe(frozen);

  // 重置 → 回到第 1 天 00:00，仍停止，调速比例保留
  expect(ctl(["reset", "--yes"]).code).toBe(0);
  await page.reload();
  await expect(page.getByTestId("world-clock")).toContainText("第 1 天 00:00");
  await expect(page.getByTestId("speed-ratio")).toContainText("600");
  await page.waitForTimeout(2500);
  expect(await clockMinute(page)).toBe(0);
});
