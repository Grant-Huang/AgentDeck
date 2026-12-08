// 悬浮会话框（工单 15）。PRODUCT CH-U1「对话随时可达」、CH-U7「对话框不跑」：
// 固定停在视口右下角，不随内容滚走；消息区自己滚动，输入框在消息区外、始终可见。
// 发送出去的只有用户输入的文字；模型出错时如实显示统一错误码。
import { useEffect, useRef, useState, type FormEvent } from "react";
import {
  ChatFailure,
  getMessages,
  sendStreaming,
  type ChatMessage,
} from "./chatApi";

const panel: React.CSSProperties = {
  position: "fixed",
  bottom: 16,
  right: 16,
  width: 340,
  height: 420,
  display: "flex",
  flexDirection: "column",
  background: "#fff",
  border: "1px solid #ccc",
  borderRadius: 12,
  boxShadow: "0 4px 16px rgba(0,0,0,0.15)",
  overflow: "hidden",
};

const messageList: React.CSSProperties = {
  flex: 1,
  overflowY: "auto",
  padding: "8px 12px",
  fontSize: 13,
};

const bubbleUser: React.CSSProperties = {
  background: "#e6f0ff",
  borderRadius: 8,
  padding: "6px 8px",
  margin: "4px 0",
  whiteSpace: "pre-wrap",
  wordBreak: "break-word",
};

const bubbleAssistant: React.CSSProperties = {
  background: "#f2f2f2",
  borderRadius: 8,
  padding: "6px 8px",
  margin: "4px 0",
  whiteSpace: "pre-wrap",
  wordBreak: "break-word",
};

const inputRow: React.CSSProperties = {
  display: "flex",
  gap: 6,
  padding: 8,
  borderTop: "1px solid #ddd",
};

/** 一条消息的展示；流式中的回答用同一副样子，只是内容还在增长。 */
function Bubble(props: { role: string; content: string }) {
  return (
    <div
      data-testid={props.role === "user" ? "chat-msg-user" : "chat-msg-assistant"}
      style={props.role === "user" ? bubbleUser : bubbleAssistant}
    >
      {props.content}
    </div>
  );
}

export function ChatBox() {
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [streaming, setStreaming] = useState<string | null>(null); // 正在流入的回答
  const [draft, setDraft] = useState("");
  const [error, setError] = useState<{ code: string; message: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const listRef = useRef<HTMLDivElement>(null);

  // 打开页面即恢复历史：刷新后会话与消息仍在（工单 15 验收项）
  useEffect(() => {
    getMessages()
      .then(setMessages)
      .catch((e: unknown) => {
        if (e instanceof ChatFailure) setError({ code: e.code, message: e.message });
        else setError({ code: "E_INTERNAL", message: String(e) });
      });
  }, []);

  // 新消息或流式内容增长时，把消息区滚到底
  useEffect(() => {
    listRef.current?.scrollTo(0, listRef.current.scrollHeight);
  }, [messages, streaming]);

  async function submit(e: FormEvent) {
    e.preventDefault();
    const text = draft.trim();
    if (!text || busy) return;
    setBusy(true);
    setError(null);
    setDraft("");
    // 先把自己说的话显示出来（服务端会先保存它，模型不可用也保留）
    setMessages((m) => [
      ...m,
      { id: -Date.now(), role: "user", content: text, created_at: 0 },
    ]);
    setStreaming("");
    try {
      const reply = await sendStreaming(text, (delta) =>
        setStreaming((s) => (s ?? "") + delta),
      );
      setStreaming(null);
      setMessages((m) => [...m, reply]);
    } catch (err) {
      setStreaming(null);
      if (err instanceof ChatFailure) setError({ code: err.code, message: err.message });
      else setError({ code: "E_INTERNAL", message: String(err) });
      // 失败后以服务端为准刷新一次：用户消息保留，不显示编造的回答
      getMessages()
        .then(setMessages)
        .catch(() => {});
    } finally {
      setBusy(false);
    }
  }

  return (
    <aside style={panel} data-testid="chat-box" aria-label="对话">
      <div ref={listRef} style={messageList} data-testid="chat-messages">
        {messages.map((m) => (
          <Bubble key={m.id} role={m.role} content={m.content} />
        ))}
        {streaming !== null && streaming.length > 0 && (
          <Bubble role="assistant" content={streaming} />
        )}
        {error && (
          <p data-testid="chat-error" style={{ color: "#b00", fontSize: 12 }}>
            {error.code}：{error.message}
          </p>
        )}
      </div>
      <form onSubmit={submit} style={inputRow}>
        <input
          data-testid="chat-input"
          aria-label="输入消息"
          placeholder="输入消息…"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          style={{ flex: 1, minWidth: 0 }}
          maxLength={4000}
        />
        <button type="submit" data-testid="chat-send" disabled={busy || !draft.trim()}>
          发送
        </button>
      </form>
    </aside>
  );
}
