// 前端入口：只挂载根组件。新增页面栏目时在 App.tsx 追加一行。
import { createRoot } from "react-dom/client";
import { App } from "./App";

createRoot(document.getElementById("root")!).render(<App />);
