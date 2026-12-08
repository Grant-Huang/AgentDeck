// 悬浮会话的接口调用（工单 15）。类型来自契约生成的 schema.d.ts。
// 只发送用户输入的对话文字；不在这里拼接任何业务数据。
import type { components } from "../../api/schema";

export type ChatMessage = components["schemas"]["ChatMessage"];
type ErrorResponse = components["schemas"]["ErrorResponse"];

/** 接口失败：带错误码，界面据此显示说明。 */
export class ChatFailure extends Error {
  constructor(
    public code: string,
    message: string,
  ) {
    super(message);
  }
}

async function jsonOrThrow(resp: Response): Promise<unknown> {
  const body = (await resp.json()) as unknown;
  if (!resp.ok) {
    const err = (body ?? {}) as ErrorResponse;
    throw new ChatFailure(err.code ?? "E_INTERNAL", err.message ?? "接口出错");
  }
  return body;
}

/** 拉取常驻会话的全部消息（服务端没有会话时会建一个空会话）。 */
export async function getMessages(): Promise<ChatMessage[]> {
  const body = (await jsonOrThrow(
    await fetch("/api/chat/messages"),
  )) as components["schemas"]["ChatMessagesResponse"];
  return body.data.messages;
}

/** 非流式发送：等完整回答。 */
export async function sendMessage(content: string): Promise<ChatMessage> {
  const body = (await jsonOrThrow(
    await fetch("/api/chat/messages", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ content }),
    }),
  )) as components["schemas"]["ChatMessageResponse"];
  return body.data.message;
}

/** SSE 帧里解析出的一个事件。 */
interface SseEvent {
  event: string;
  data: Record<string, unknown> | null;
}

/** 从一段缓冲里解析所有完整的 SSE 帧，返回剩余的不完整部分。 */
function drainFrames(
  buf: string,
  onEvent: (e: SseEvent) => void,
): string {
  let rest = buf;
  let idx: number;
  while ((idx = rest.indexOf("\n\n")) >= 0) {
    const frame = rest.slice(0, idx);
    rest = rest.slice(idx + 2);
    let event = "message";
    let data: Record<string, unknown> | null = null;
    for (const line of frame.split("\n")) {
      if (line.startsWith("event:")) event = line.slice(6).trim();
      if (line.startsWith("data:")) {
        try {
          data = JSON.parse(line.slice(5).trim()) as Record<string, unknown>;
        } catch {
          data = null;
        }
      }
    }
    onEvent({ event, data });
  }
  return rest;
}

/**
 * 流式发送：走 SSE，每收到一段回答就调一次 `onDelta`；
 * 结束时 resolve 成 done 事件里的完整消息。
 *
 * 失败的处理（工单 15 验收项“流式失败退回非流式”）：
 * - 流式请求根本没建立起来（网络断了、代理把 SSE 掐了）：自动退回非流式重发一次；
 * - 服务端给了明确的错误（非 2xx 的 JSON，或 SSE 里的 error 事件）：如实抛出错误码，不重发；
 * - 收到过内容之后流才断：也不重发（避免用户消息重复入库），如实报错。
 */
export async function sendStreaming(
  content: string,
  onDelta: (text: string) => void,
): Promise<ChatMessage> {
  let resp: Response;
  try {
    resp = await fetch("/api/chat/messages/stream", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ content }),
    });
  } catch {
    // 流式没建立起来 → 退回非流式
    return sendMessage(content);
  }
  if (!resp.ok) {
    await jsonOrThrow(resp); // 非 2xx：抛出统一错误码
  }
  if (!resp.body) {
    throw new ChatFailure("E_INTERNAL", "流式响应没有内容");
  }

  const reader = resp.body.getReader();
  const decoder = new TextDecoder();
  let buf = "";
  let finalMessage: ChatMessage | null = null;
  let failure: ChatFailure | null = null;
  let gotAny = false;

  const handle = (e: SseEvent) => {
    if (e.event === "delta" && typeof e.data?.text === "string") {
      gotAny = true;
      onDelta(e.data.text);
    } else if (e.event === "done" && e.data) {
      finalMessage = (e.data as { message: ChatMessage }).message;
    } else if (e.event === "error" && e.data) {
      const d = e.data as { code?: string; message?: string };
      failure = new ChatFailure(d.code ?? "E_INTERNAL", d.message ?? "模型出错");
    }
  };

  while (finalMessage === null && failure === null) {
    let chunk;
    try {
      chunk = await reader.read();
    } catch {
      break; // 读流时断了
    }
    if (chunk.done) break;
    buf = drainFrames(buf + decoder.decode(chunk.value, { stream: true }), handle);
  }

  if (finalMessage !== null) return finalMessage;
  if (failure !== null) throw failure;
  if (gotAny) {
    // 收到过内容但没等到 done：如实报错，不重发
    throw new ChatFailure("E_INTERNAL", "流式回答中断");
  }
  // 一个字都没收到流就结束了 → 退回非流式
  return sendMessage(content);
}
