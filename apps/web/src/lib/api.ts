/**
 * Typed client for the local Control API. Requests go through the Next.js
 * rewrite at /api/v1 → the Rust API. The bearer token is a local
 * development token (not a secret); real auth is out of scope for the demo.
 */
const BASE = "/api/v1";
const TOKEN = process.env.NEXT_PUBLIC_STUDIO_TOKEN ?? "dev-local-token";

export class ApiError extends Error {
  constructor(
    public status: number,
    public code: string,
    message: string,
    public requestId?: string,
  ) {
    super(message);
  }
}

export async function api<T = unknown>(path: string, init?: { method?: string; body?: unknown; signal?: AbortSignal }): Promise<T> {
  let res: Response;
  try {
    res = await fetch(BASE + path, {
      method: init?.method ?? (init?.body !== undefined ? "POST" : "GET"),
      headers: { authorization: `Bearer ${TOKEN}`, ...(init?.body !== undefined ? { "content-type": "application/json" } : {}) },
      body: init?.body !== undefined ? JSON.stringify(init.body) : undefined,
      signal: init?.signal,
      cache: "no-store",
    });
  } catch (e) {
    if ((e as Error).name === "AbortError") throw e;
    throw new ApiError(0, "api_unreachable", "The local API is not reachable. Start it with `pnpm dev` (or `cargo run --release -p studio-api`).");
  }
  const text = await res.text();
  let json: unknown = null;
  try {
    json = text ? JSON.parse(text) : null;
  } catch {
    /* non-JSON */
  }
  if (!res.ok) {
    const err = (json as { error?: { code: string; message: string; requestId?: string } } | null)?.error;
    if (res.status >= 500 && !err) throw new ApiError(res.status, "api_unreachable", "The local API is not reachable. Start it with `pnpm dev`.");
    throw new ApiError(res.status, err?.code ?? "http_" + res.status, err?.message ?? res.statusText, err?.requestId);
  }
  return json as T;
}

export const apiUrl = (path: string) => BASE + path;
export const authHeader = () => ({ authorization: `Bearer ${TOKEN}` });

export interface SseHandlers {
  onEvent: (event: string, data: unknown) => void;
}

/** POST that streams a server-sent-event response. Abort via the signal to cancel. */
export async function postSse(path: string, body: unknown, handlers: SseHandlers, signal?: AbortSignal) {
  const res = await fetch(BASE + path, {
    method: "POST",
    headers: { ...authHeader(), "content-type": "application/json", accept: "text/event-stream" },
    body: JSON.stringify(body),
    signal,
  });
  if (!res.ok || !res.body) {
    const t = await res.text().catch(() => "");
    let msg = "Assistant request failed";
    try {
      msg = JSON.parse(t).error.message;
    } catch {}
    throw new ApiError(res.status, "assistant_failed", msg);
  }
  const reader = res.body.getReader();
  const dec = new TextDecoder();
  let buf = "";
  for (;;) {
    const { value, done } = await reader.read();
    if (done) break;
    buf += dec.decode(value, { stream: true });
    let idx;
    while ((idx = buf.indexOf("\n\n")) >= 0) {
      const chunk = buf.slice(0, idx);
      buf = buf.slice(idx + 2);
      let ev = "message";
      const data: string[] = [];
      for (const line of chunk.split("\n")) {
        if (line.startsWith("event:")) ev = line.slice(6).trim();
        else if (line.startsWith("data:")) data.push(line.slice(5).trimStart());
      }
      if (data.length) {
        let parsed: unknown = data.join("\n");
        try {
          parsed = JSON.parse(parsed as string);
        } catch {}
        handlers.onEvent(ev, parsed);
      }
    }
  }
}
