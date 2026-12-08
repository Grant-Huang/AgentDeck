import { defineConfig } from "@playwright/test";

// 浏览器冒烟测试：假定 `make up` 已把整套服务跑起来（`make smoke` 会先启动再测）
export default defineConfig({
  // 用 list 报告：默认的 html 报告失败时会开服务器卡住不退出
  reporter: "list",
  testDir: "./tests",
  use: { baseURL: "http://127.0.0.1:5173" },
});
