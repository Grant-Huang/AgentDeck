import { expect, test } from "@playwright/test";

// 口令登录的浏览器测试（工单 02）。
// 假定服务端是一份全新数据（make smoke 会用全新目录启动）：先设置口令，再退出、错误登录、正确登录。
const PASS = "browser-test-passphrase";

test("设置口令 → 退出 → 错误口令被拒 → 正确口令进入桌面", async ({ page }) => {
  await page.goto("/");
  // 没登录：看不到桌面，只看到设置口令表单
  await expect(page.getByTestId("desktop")).toHaveCount(0);
  await page.getByLabel("口令").fill(PASS);
  await page.getByRole("button", { name: "设置并进入" }).click();
  await expect(page.getByTestId("desktop-home")).toBeVisible();

  // 刷新后登录状态（HttpOnly cookie）仍在
  await page.reload();
  await expect(page.getByTestId("desktop-home")).toBeVisible();

  await page.getByRole("button", { name: "退出登录" }).click();
  await expect(page.getByTestId("login-form")).toBeVisible();
  await expect(page.getByTestId("desktop")).toHaveCount(0);

  await page.getByLabel("口令").fill("wrong-passphrase");
  await page.getByRole("button", { name: "登录" }).click();
  await expect(page.getByTestId("auth-error")).toContainText("E_AUTH_BAD_PASSPHRASE");
  await expect(page.getByTestId("desktop")).toHaveCount(0);

  await page.getByLabel("口令").fill(PASS);
  await page.getByRole("button", { name: "登录" }).click();
  await expect(page.getByTestId("desktop-home")).toBeVisible();

  // cookie 脚本读不到（HttpOnly）
  expect(await page.evaluate(() => document.cookie)).not.toContain("agentdeck_session");
});
