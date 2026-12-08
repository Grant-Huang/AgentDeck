import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// 开发服务器：把 /api 转发给本机服务端（端口见 Makefile，默认 8787）
const apiPort = process.env.AGENTDECK_PORT ?? "8787";

export default defineConfig({
  plugins: [react()],
  server: {
    proxy: { "/api": `http://127.0.0.1:${apiPort}` },
  },
});
