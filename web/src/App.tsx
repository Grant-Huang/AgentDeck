// 根组件：固定页面。各特性栏目在此处“追加一行”引入，不要改别的行。
import { AuthGate } from "./features/auth/AuthGate";
import { DesktopHome } from "./features/auth/DesktopHome";
import { HealthPanel } from "./features/health/HealthPanel";
import { ChatBox } from "./features/chat/ChatBox";
import { WorldClockBar } from "./features/world/WorldClockBar";
import { DeviceMatrix } from "./features/devices/DeviceMatrix";
import { FollowList } from "./features/cases/FollowList";
import { CaseBoard } from "./features/cases/CaseBoard";
import { AchievementCard } from "./features/analysis/AchievementCard";

export function App() {
  return (
    <main style={{ fontFamily: "sans-serif", padding: 24 }}>
      <h1>AgentDeck</h1>
      <HealthPanel />
      <AuthGate>
        <WorldClockBar />
        <DesktopHome />
        <FollowList />
        <DeviceMatrix />
        <CaseBoard />
        <AchievementCard />
        <ChatBox />
      </AuthGate>
    </main>
  );
}
