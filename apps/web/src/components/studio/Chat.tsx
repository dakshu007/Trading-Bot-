"use client";
import { useEffect, useRef, useState } from "react";
import { AlertTriangle, ArrowUp, Bot, Check, CircleSlash, HelpCircle, Sparkles, Square, User, X } from "lucide-react";
import type { AssistantResult, Profile } from "@/lib/types-studio";
import { Badge, Button } from "@/components/ui";
import { Segmented } from "@/components/app/Page";
import { cn } from "@/lib/cn";
import { DiffList } from "./DiffList";

export interface ChatMessage {
  id: number;
  role: "user" | "assistant";
  text: string;
  streaming?: boolean;
  cancelled?: boolean;
  error?: string;
  result?: AssistantResult;
  hadCurrent?: boolean;
  proposal?: "pending" | "accepted" | "discarded";
  modelId?: string;
}

export const EXAMPLES: { label: string; prompt: string; kind: "proposal" | "edit" | "ambiguous" | "unsupported" }[] = [
  { kind: "proposal", label: "Active & liquid", prompt: "Buy unusually active tokens with liquidity above 100 SOL, stop loss 6%, take profit 12%" },
  { kind: "proposal", label: "RSI dip", prompt: "Buy when RSI is below 30 on 1 minute candles and liquidity is above 100 SOL, hold max 2 hours" },
  { kind: "proposal", label: "Breakout", prompt: "Buy breakouts: price up 5% in 10 minutes with more buys than sells, stop loss 6%" },
  { kind: "proposal", label: "EMA crossover", prompt: "Trade an EMA crossover on active tokens, at most 3 positions" },
  { kind: "proposal", label: "Multi-rule", prompt: "Active tokens with liquidity over 120 SOL, momentum 4% in 5 minutes, stop loss 7%, take profit 14%, max 2 positions" },
  { kind: "ambiguous", label: "Vague idea", prompt: "Make me some money" },
  { kind: "unsupported", label: "Unsupported data", prompt: "Buy when Twitter sentiment is bullish" },
];

export const EDIT_EXAMPLES = ["Change the stop loss to 5%", "Add RSI below 35", "Set take profit to 25%", "Make it hold for at most 10 minutes"];

function StatusBadge({ status }: { status: string }) {
  if (status === "proposal")
    return (
      <Badge variant="accent">
        <Sparkles className="size-3" aria-hidden /> Proposal
      </Badge>
    );
  if (status === "needs_clarification")
    return (
      <Badge variant="warning">
        <HelpCircle className="size-3" aria-hidden /> Needs clarification
      </Badge>
    );
  if (status === "unsupported")
    return (
      <Badge variant="negative">
        <CircleSlash className="size-3" aria-hidden /> Not supported
      </Badge>
    );
  return (
    <Badge variant="negative">
      <AlertTriangle className="size-3" aria-hidden /> Error
    </Badge>
  );
}

function AssistantBody({ m, onAccept, onDiscard, onAsk }: { m: ChatMessage; onAccept: () => void; onDiscard: () => void; onAsk: (q: string) => void }) {
  const r = m.result?.response;
  const v = m.result?.validation;
  if (!r) {
    return (
      <div className="text-[13.5px] leading-relaxed text-fg">
        {m.text}
        {m.streaming && <span className="ml-0.5 inline-block h-3.5 w-1.5 translate-y-0.5 animate-pulse bg-accent" aria-hidden />}
        {m.cancelled && <p className="mt-1 text-[12px] text-fg-subtle">Cancelled. The draft was not changed.</p>}
        {m.error && <p className="mt-1 text-[12.5px] text-negative">{m.error} The draft was not changed.</p>}
      </div>
    );
  }
  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center gap-2">
        <StatusBadge status={r.status} />
        <span className="font-mono text-[10.5px] text-fg-subtle" title={r.provenance.routingReason}>
          {r.provenance.mock ? "Mock model" : r.provenance.provider} · routed to {r.provenance.routedModelId} · {r.provenance.profileLabel} · {r.provenance.promptVersion}
        </span>
      </div>
      <p className="text-[13.5px] leading-relaxed text-fg">{r.summary}</p>
      {r.questions.length > 0 && (
        <div className="space-y-1.5">
          <p className="text-[11px] font-semibold uppercase tracking-[0.12em] text-fg-subtle">Questions</p>
          <ul className="space-y-1">
            {r.questions.map((q, i) => (
              <li key={i}>
                <button type="button" onClick={() => onAsk(q)} className="w-full rounded-md border border-warning/25 bg-warning-soft/50 px-2.5 py-1.5 text-left text-[12.5px] text-fg hover:border-warning/50">
                  {q}
                </button>
              </li>
            ))}
          </ul>
        </div>
      )}
      {r.proposedStrategy && v && (
        <div className={cn("rounded-xl border p-3", m.proposal === "accepted" ? "border-positive/30 bg-positive-soft/30" : m.proposal === "discarded" ? "border-line opacity-60" : "border-accent/30 bg-accent-soft/20")}>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <p className="text-[13px] font-semibold text-fg">{r.proposedStrategy.name}</p>
            {v.valid ? <Badge variant="positive">Compiles · {v.rules.length} rule{v.rules.length === 1 ? "" : "s"}</Badge> : <Badge variant="negative">{v.errors.length} validation error(s)</Badge>}
          </div>
          {m.result?.diff ? (
            <div className="mt-2.5">
              <p className="mb-1 text-[11px] font-semibold uppercase tracking-[0.12em] text-fg-subtle">Changes vs current draft</p>
              <DiffList items={m.result.diff} />
            </div>
          ) : (
            <ul className="mt-2 space-y-1">
              {v.rules.map((rule) => (
                <li key={rule.id} className="flex gap-2 text-[12.5px] text-fg">
                  <span className="mt-0.5 shrink-0 rounded bg-white/[0.06] px-1 font-mono text-[10px] text-fg-muted">{rule.group}</span>
                  {rule.description}
                </li>
              ))}
              {v.policyLines.slice(0, 4).map((l, i) => (
                <li key={"p" + i} className="flex gap-2 text-[12.5px] text-fg-muted">
                  <span className="mt-0.5 shrink-0 rounded bg-white/[0.06] px-1 font-mono text-[10px] text-fg-subtle">policy</span>
                  {l}
                </li>
              ))}
            </ul>
          )}
          {v.errors.length > 0 && (
            <ul className="mt-2 space-y-0.5 text-[12px] text-negative">
              {v.errors.map((e, i) => (
                <li key={i}>
                  {e.path}: {e.message}
                </li>
              ))}
            </ul>
          )}
          {r.assumptions.length > 0 && (
            <div className="mt-3">
              <p className="mb-1 text-[11px] font-semibold uppercase tracking-[0.12em] text-warning">Assumptions to review</p>
              <ul className="list-disc space-y-0.5 pl-4 text-[12.5px] text-fg-muted marker:text-warning/70">
                {r.assumptions.map((a, i) => (
                  <li key={i}>{a}</li>
                ))}
              </ul>
            </div>
          )}
          <div className="mt-3 flex items-center gap-2">
            {m.proposal === "pending" ? (
              <>
                <Button size="sm" onClick={onAccept} disabled={!v.valid} data-testid="accept-proposal">
                  <Check className="size-3.5" aria-hidden /> Accept as draft
                </Button>
                <Button size="sm" variant="ghost" onClick={onDiscard}>
                  <X className="size-3.5" aria-hidden /> Discard
                </Button>
                <span className="text-[11.5px] text-fg-subtle">Nothing changes until you accept.</span>
              </>
            ) : (
              <span className={cn("text-[12px]", m.proposal === "accepted" ? "text-positive" : "text-fg-subtle")}>{m.proposal === "accepted" ? "Accepted into the draft — not yet saved." : "Discarded."}</span>
            )}
          </div>
        </div>
      )}
      {r.warnings.length > 0 && (
        <ul className="space-y-0.5 text-[11.5px] text-fg-subtle">
          {r.warnings.map((w, i) => (
            <li key={i}>⚠ {w}</li>
          ))}
        </ul>
      )}
    </div>
  );
}

export function Chat({
  messages,
  streaming,
  onSend,
  onCancel,
  onAccept,
  onDiscard,
  profile,
  setProfile,
  hasDraft,
}: {
  messages: ChatMessage[];
  streaming: boolean;
  onSend: (text: string) => void;
  onCancel: () => void;
  onAccept: (id: number) => void;
  onDiscard: (id: number) => void;
  profile: Profile | "auto";
  setProfile: (p: Profile | "auto") => void;
  hasDraft: boolean;
}) {
  const [text, setText] = useState("");
  const listRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    const el = listRef.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [messages]);

  const send = (t = text) => {
    const s = t.trim();
    if (!s || streaming) return;
    onSend(s);
    setText("");
  };

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-line px-4 py-2.5">
        <div className="flex items-center gap-2">
          <Bot className="size-4 text-accent" aria-hidden />
          <h2 className="text-[13px] font-semibold">Strategy assistant</h2>
          <Badge variant="demo">Mock AI</Badge>
        </div>
        <Segmented
          label="Model profile"
          value={profile}
          onChange={setProfile}
          options={[
            { value: "auto", label: "Auto" },
            { value: "deep", label: "Deep" },
            { value: "balanced", label: "Balanced" },
            { value: "fast", label: "Fast" },
          ]}
        />
      </div>
      <div ref={listRef} className="min-h-0 flex-1 space-y-4 overflow-y-auto px-4 py-4" aria-live="polite" aria-busy={streaming}>
        {messages.length === 0 && (
          <div className="mx-auto max-w-lg py-6 text-center">
            <div className="mx-auto grid size-11 place-items-center rounded-2xl bg-accent-soft text-accent">
              <Sparkles className="size-5" aria-hidden />
            </div>
            <h3 className="mt-3 text-base font-semibold">Describe a trading idea in plain words</h3>
            <p className="mt-1 text-[13px] leading-relaxed text-fg-muted">
              The assistant turns it into explicit rules you can read and edit. It never changes your draft on its own, never trades, and runs as a deterministic <strong className="text-fg">mock</strong> in this demo — no API key needed.
            </p>
            <div className="mt-4 flex flex-wrap justify-center gap-1.5">
              {EXAMPLES.map((e) => (
                <button
                  key={e.label}
                  type="button"
                  onClick={() => send(e.prompt)}
                  title={e.prompt}
                  className={cn(
                    "rounded-full border px-3 py-1 text-[12px] transition-colors",
                    e.kind === "proposal" && "border-line-strong text-fg-muted hover:border-accent/50 hover:text-fg",
                    e.kind === "ambiguous" && "border-warning/30 text-warning/90 hover:border-warning/60",
                    e.kind === "unsupported" && "border-negative/30 text-negative/90 hover:border-negative/60",
                  )}
                >
                  {e.label}
                </button>
              ))}
            </div>
            <p className="mt-2 text-[11px] text-fg-subtle">Amber and red examples show how the assistant handles vague or unsupported requests.</p>
          </div>
        )}
        {messages.map((m) => (
          <div key={m.id} className={cn("flex gap-2.5", m.role === "user" && "flex-row-reverse")}>
            <div className={cn("grid size-7 shrink-0 place-items-center rounded-lg", m.role === "user" ? "bg-surface-3 text-fg-muted" : "bg-accent-soft text-accent")} aria-hidden>
              {m.role === "user" ? <User className="size-3.5" /> : <Bot className="size-3.5" />}
            </div>
            <div className={cn("min-w-0 max-w-[92%] rounded-xl px-3.5 py-2.5", m.role === "user" ? "bg-surface-3 text-[13.5px] text-fg" : "border border-line bg-surface/70")}>
              <span className="sr-only">{m.role === "user" ? "You:" : "Assistant:"}</span>
              {m.role === "user" ? m.text : <AssistantBody m={m} onAccept={() => onAccept(m.id)} onDiscard={() => onDiscard(m.id)} onAsk={(q) => { setText(q.replace(/\?$/, "") + ": "); inputRef.current?.focus(); }} />}
            </div>
          </div>
        ))}
      </div>
      <div className="border-t border-line p-3">
        {hasDraft && messages.length > 0 && !streaming && (
          <div className="mb-2 flex gap-1.5 overflow-x-auto pb-0.5">
            {EDIT_EXAMPLES.map((e) => (
              <button key={e} type="button" onClick={() => send(e)} className="shrink-0 rounded-full border border-line-strong px-2.5 py-0.5 text-[11.5px] text-fg-muted hover:border-accent/50 hover:text-fg">
                {e}
              </button>
            ))}
          </div>
        )}
        <form
          onSubmit={(e) => {
            e.preventDefault();
            send();
          }}
          className="flex items-end gap-2 rounded-xl border border-line-strong bg-bg/60 p-1.5 focus-within:border-accent/50 focus-within:ring-2 focus-within:ring-accent/15"
        >
          <label htmlFor="assistant-input" className="sr-only">
            Message the strategy assistant
          </label>
          <textarea
            id="assistant-input"
            ref={inputRef}
            data-testid="assistant-input"
            rows={2}
            maxLength={2000}
            value={text}
            onChange={(e) => setText(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.shiftKey) {
                e.preventDefault();
                send();
              }
            }}
            placeholder={hasDraft ? "Ask for a change, e.g. “set the stop loss to 5%”…" : "e.g. Find unusually active tokens, avoid illiquid pools, 1 SOL per trade…"}
            className="max-h-40 min-h-[44px] flex-1 resize-none bg-transparent px-2 py-1.5 text-[13.5px] text-fg placeholder:text-fg-subtle focus:outline-none"
          />
          {streaming ? (
            <Button type="button" size="sm" variant="secondary" onClick={onCancel} aria-label="Stop generating">
              <Square className="size-3.5" aria-hidden /> Stop
            </Button>
          ) : (
            <Button type="submit" size="sm" disabled={!text.trim()} aria-label="Send message" data-testid="assistant-send">
              <ArrowUp className="size-4" aria-hidden />
            </Button>
          )}
        </form>
        <p className="mt-1.5 px-1 text-[10.5px] text-fg-subtle">Enter to send · Shift+Enter for a new line · proposals are validated by the deterministic compiler before you can save them.</p>
      </div>
    </div>
  );
}
