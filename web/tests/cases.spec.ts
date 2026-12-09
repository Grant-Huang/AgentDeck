import { expect, test } from "@playwright/test";

// 案例栏目的浏览器测试（工单 06）。
// 假定 `make smoke` 已启动整套服务；冒烟环境里世界时钟未启动（控制走本机管理套接字，
// 不由浏览器测试碰），所以引擎没有读到过世界分钟，案例列表是确定的“空”。
// 覆盖：两个栏目（“为你关注”、案例看板）都在登录后可见、空态文案明确；
// 排序与超时标红在服务端集成测试（cases_flow.rs）覆盖。
const PASS = "browser-test-passphrase";
const ORIGIN = "http://127.0.0.1:5173";

test.use({ viewport: { width: 1280, height: 720 } });

/** 登录：与 devices.spec.ts 一样，先等 auth.spec 设好口令，再用接口登录。 */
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

test("登录后出现“为你关注”与案例看板，冒烟环境（世界未启动）显示明确的空态", async ({
  page,
}) => {
  await loginViaApi(page);
  await page.goto("/");

  // 两个栏目都在（首页固定栏目，MOM_DESK 首页栏目）
  await expect(page.getByTestId("follow-list")).toBeVisible();
  await expect(page.getByTestId("case-board")).toBeVisible();

  // 冒烟环境世界未启动：没有案例，两个栏目都显示明确的空态文案
  await expect(page.getByTestId("follow-empty")).toHaveText("暂无需要你关注的案例");
  await expect(page.getByTestId("case-empty")).toHaveText("还没有案例");
});

test("案例接口不可用时栏目显示明确错误，页面其余部分不受影响", async ({ page }) => {
  await loginViaApi(page);
  // 拦掉案例接口，模拟服务端异常：两个栏目各自显示错误，不白屏
  await page.route("**/api/cases", (route) => route.fulfill({ status: 500, body: "boom" }));
  await page.goto("/");

  await expect(page.getByTestId("follow-error")).toBeVisible();
  await expect(page.getByTestId("case-error")).toBeVisible();
  // 设备矩阵不受影响（各栏目独立，一个出错不拖垮页面）
  await expect(page.getByTestId("device-matrix")).toBeVisible();
});
