import { expect, test } from "@playwright/test";

// 冒烟：浏览器打开固定页面，能看到服务端版本与两个库的版本（前端 → 服务端 → 数据库走通）
test("首页显示服务端与两个数据库的版本", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByTestId("server-version")).toContainText("0.1.0");
  await expect(page.getByTestId("core-db")).toContainText("core");
  await expect(page.getByTestId("mode-db")).toContainText("mode");
});
