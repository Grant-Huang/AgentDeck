import { expect, test } from "@playwright/test";

// 悬浮会话的浏览器测试（工单 15）。
// 假定 make smoke 用全新数据启动。auth.spec.ts 先跑（字母序在前），口令可能已被它设置；
// 这里兼容两种状态：是设置页就设置，是登录页就登录。
// 冒烟环境没有配置模型（AGENTDECK_MODEL_* 未设置），所以发送一律得到
// E_MODEL_NOT_CONFIGURED —— 用它验证“如实显示统一错误码”与回退路径。
const PASS = "browser-test-passphrase";

// 桌面视口：AC10 的视口尺寸清单还没定，这里先用常见的桌面尺寸
test.use({ viewport: { width: 1280, height: 720 } });

async function login(page: import("@playwright/test").Page) {
  // auth.spec.ts 与本文件并行跑：通常它先把口令设好（setup 只能一次）。
  // 先轮询等它设好；一直没设好（例如单独跑本文件）才由我们自己设置。
  for (let i = 0; i < 20; i++) {
    const status = (await page.request
      .get("/api/auth/status")
      .then((r) => r.json())) as { data?: { configured?: boolean } };
    if (status.data?.configured) break;
    await page.waitForTimeout(500);
  }
  await page.goto("/");
  await page.getByLabel("口令").fill(PASS);
  const setup = page.getByRole("button", { name: "设置并进入" });
  if ((await setup.count()) > 0) {
    await setup.click();
  } else {
    await page.getByRole("button", { name: "登录" }).click();
  }
  try {
    await expect(page.getByTestId("desktop-home")).toBeVisible({ timeout: 3000 });
  } catch {
    // 极少数情况：轮询期间口令仍被抢先设置 → 刷新后走登录
    await page.goto("/");
    await page.getByLabel("口令").fill(PASS);
    await page.getByRole("button", { name: "登录" }).click();
    await expect(page.getByTestId("desktop-home")).toBeVisible();
  }
}

test("悬浮框固定右下、窗口不滚动、输入框始终可见", async ({ page }) => {
  await login(page);
  const box = page.getByTestId("chat-box");
  await expect(box).toBeVisible();

  // 固定定位：不随内容滚走（CH-U7）
  const position = await box.evaluate((el) => getComputedStyle(el).position);
  expect(position).toBe("fixed");

  // 锚定在视口右下角：右缘、下缘都贴边（16px 余量），整个盒子在视口内
  const viewport = page.viewportSize()!;
  const rect = await box.boundingBox();
  expect(rect).not.toBeNull();
  expect(rect!.x).toBeGreaterThan(0);
  expect(rect!.y).toBeGreaterThan(0);
  expect(rect!.x + rect!.width).toBeLessThanOrEqual(viewport.width);
  expect(rect!.y + rect!.height).toBeLessThanOrEqual(viewport.height);
  expect(viewport.width - (rect!.x + rect!.width)).toBeLessThan(30);
  expect(viewport.height - (rect!.y + rect!.height)).toBeLessThan(30);

  // 窗口本身不出现页面级滚动（AC10 的窗口约束）
  const scrollable = await page.evaluate(
    () =>
      document.documentElement.scrollHeight > document.documentElement.clientHeight,
  );
  expect(scrollable).toBe(false);

  // 输入框在视口内可见
  const input = page.getByTestId("chat-input");
  await expect(input).toBeVisible();
  const inputRect = await input.boundingBox();
  expect(inputRect).not.toBeNull();
  expect(inputRect!.y + inputRect!.height).toBeLessThanOrEqual(viewport.height);
});

test("发送失败如实显示统一错误码；说过的话刷新后仍在", async ({ page }) => {
  await login(page);
  await page.getByTestId("chat-input").fill("测试消息：这条会失败");
  await page.getByTestId("chat-send").click();

  // 冒烟环境未配置模型 → 统一错误码如实显示
  await expect(page.getByTestId("chat-error")).toContainText("E_MODEL_NOT_CONFIGURED");
  // 没有编造的回答
  await expect(page.getByTestId("chat-msg-assistant")).toHaveCount(0);
  // 用户消息保留
  await expect(page.getByTestId("chat-msg-user")).toContainText("测试消息：这条会失败");

  // 刷新后仍在（会话与消息保存）
  await page.reload();
  await expect(page.getByTestId("desktop-home")).toBeVisible();
  await expect(page.getByTestId("chat-msg-user")).toContainText("测试消息：这条会失败");
});

test("流式失败自动退回非流式", async ({ page }) => {
  // 掐断流式请求（请求根本发不出去）→ 客户端应改走非流式接口
  await page.route("**/api/chat/messages/stream", (route) => route.abort());
  let nonStreamPosts = 0;
  await page.route("**/api/chat/messages", (route) => {
    if (route.request().method() === "POST") nonStreamPosts += 1;
    return route.continue();
  });

  await login(page);
  await page.getByTestId("chat-input").fill("回退路径测试");
  await page.getByTestId("chat-send").click();

  // 退回非流式后，服务端照样给出确定性错误（未配置模型），如实显示
  await expect(page.getByTestId("chat-error")).toContainText("E_MODEL_NOT_CONFIGURED");
  expect(nonStreamPosts).toBeGreaterThanOrEqual(1, "应回退到非流式接口重试");
});
