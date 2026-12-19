"use client";
import { useState } from "react";
import { ChevronRight } from "lucide-react";
import { Badge } from "@/components/ui";
import { Table, th, td } from "@/components/app/Page";
import { Mono } from "@/components/ops/common";
import { bps, duration, price, shortHash, sol, toBig, utcTime } from "@/lib/format";
import { cn } from "@/lib/cn";
import type { DecisionTrace, LedgerBalance, Order, Position } from "@/lib/types-ops";

const decisionStyle: Record<string, { variant: "positive" | "negative" | "warning" | "neutral" | "accent"; label: string }> = {
  enter: { variant: "positive", label: "Entry" },
  exit: { variant: "accent", label: "Exit" },
  blocked: { variant: "warning", label: "Risk block" },
  skip_false: { variant: "neutral", label: "Skip" },
  skip_unknown: { variant: "neutral", label: "Unknown" },
  info: { variant: "neutral", label: "Info" },
};

function fmtVal(v: unknown): string {
  if (v === null || v === undefined) return "Unknown";
  if (typeof v === "number") return Number.isInteger(v) ? v.toLocaleString("en-US") : v.toLocaleString("en-US", { maximumFractionDigits: 4 });
  if (typeof v === "string") {
    if (/^-?\d{6,}$/.test(v)) return sol(v, 3);
    return v;
  }
  return JSON.stringify(v);
}

const triStyle = { true: "text-positive", false: "text-negative", unknown: "text-warning" } as const;

export function TraceItem({ t, defaultOpen = false }: { t: DecisionTrace; defaultOpen?: boolean }) {
  const [open, setOpen] = useState(defaultOpen);
  const st = decisionStyle[t.decision] ?? { variant: "neutral" as const, label: t.decision };
  const hasDetail = t.rules.length > 0 || t.features.length > 0 || !!t.risk;
  return (
    <li className="relative pl-5">
      <span aria-hidden className={cn("absolute left-0 top-2.5 size-2 rounded-full ring-4 ring-bg", t.decision === "enter" ? "bg-positive" : t.decision === "exit" ? "bg-accent" : t.decision === "blocked" ? "bg-warning" : "bg-fg-subtle")} />
      <button
        type="button"
        onClick={() => hasDetail && setOpen(!open)}
        aria-expanded={hasDetail ? open : undefined}
        className={cn("flex w-full items-start gap-2 rounded-lg px-2 py-1.5 text-left", hasDetail && "hover:bg-white/[0.03] focus-visible:outline-2 focus-visible:outline-accent")}
      >
        <span className="tabular w-[62px] shrink-0 pt-0.5 font-mono text-[11px] text-fg-subtle">{utcTime(t.tMs)}</span>
        <Badge variant={st.variant} className="shrink-0">
          {st.label}
        </Badge>
        <span className="min-w-0 flex-1 text-[12.5px]">
          <span className="font-semibold text-fg">{t.symbol}</span> <span className="text-fg-muted">{t.summary}</span>
          {t.risk && !t.risk.allowed && t.risk.code && <span className="ml-1.5 font-mono text-[11px] text-warning">[{t.risk.code}]</span>}
        </span>
        {hasDetail && <ChevronRight className={cn("mt-0.5 size-3.5 shrink-0 text-fg-subtle transition-transform", open && "rotate-90")} aria-hidden />}
      </button>
      {open && (
        <div className="mb-2 ml-2 mt-1 space-y-3 rounded-lg border border-line bg-bg/50 p-3 text-[12px]">
          {t.rules.length > 0 && (
            <div>
              <div className="mb-1 text-[10.5px] font-medium uppercase tracking-[0.1em] text-fg-subtle">Rule evaluation</div>
              <ul className="space-y-1">
                {t.rules.map((r) => (
                  <li key={r.ruleId} className="flex flex-wrap items-baseline gap-x-2">
                    <Mono className="text-[11px]">{r.ruleId}</Mono>
                    <span className="text-fg-muted">{r.description}</span>
                    <span className="tabular text-fg-subtle">
                      ({fmtVal(r.left)} vs {fmtVal(r.right)})
                    </span>
                    <span className={cn("font-mono text-[11px] font-semibold uppercase", triStyle[r.result])}>{r.result}</span>
                  </li>
                ))}
              </ul>
            </div>
          )}
          {t.features.length > 0 && (
            <div>
              <div className="mb-1 text-[10.5px] font-medium uppercase tracking-[0.1em] text-fg-subtle">Feature snapshot</div>
              <dl className="grid grid-cols-[minmax(0,1fr)_auto] gap-x-4 gap-y-0.5">
                {t.features.map((f) => (
                  <div key={f.feature} className="contents">
                    <dt className="text-fg-muted">{f.feature}</dt>
                    <dd className={cn("tabular text-right", f.value === null && "text-warning")}>{fmtVal(f.value)}</dd>
                  </div>
                ))}
              </dl>
            </div>
          )}
          {t.risk && (
            <div>
              <div className="mb-1 text-[10.5px] font-medium uppercase tracking-[0.1em] text-fg-subtle">Risk engine</div>
              <p className={t.risk.allowed ? "text-positive" : "text-warning"}>
                {t.risk.allowed ? "Allowed" : "Denied"}
                {t.risk.code ? ` · ${t.risk.code}` : ""} — <span className="text-fg-muted">{t.risk.message}</span>
              </p>
              {t.risk.evidence.length > 0 && (
                <p className="mt-0.5 font-mono text-[11px] text-fg-subtle">{t.risk.evidence.map(([k, v]) => `${k}=${/^\d{7,}$/.test(v) ? sol(v, 3) : v}`).join("  ·  ")}</p>
              )}
            </div>
          )}
          <p className="font-mono text-[10.5px] text-fg-subtle">
            trace {t.id} · event #{t.eventSeq} · strategy {shortHash(t.strategyHash)}
            {t.orderId ? ` · order ${t.orderId}` : ""}
            {t.evalNs !== null ? ` · eval ${t.evalNs} ns (wall clock, not hashed)` : ""}
          </p>
        </div>
      )}
    </li>
  );
}

export function TraceTimeline({ traces, filter }: { traces: DecisionTrace[]; filter: string }) {
  const list = traces.filter((t) => filter === "all" || (filter === "orders" ? t.decision === "enter" || t.decision === "exit" : filter === "blocked" ? t.decision === "blocked" : filter === "skips" ? t.decision.startsWith("skip") || t.decision === "info" : true));
  if (!list.length) return <p className="py-6 text-center text-[12.5px] text-fg-subtle">No decisions of this kind yet.</p>;
  return (
    <ol className="relative space-y-0.5 before:absolute before:bottom-2 before:left-[3.5px] before:top-2 before:w-px before:bg-line" aria-label="Decision timeline, newest first">
      {list.map((t) => (
        <TraceItem key={t.id} t={t} />
      ))}
    </ol>
  );
}

const stateVariant = (s: string): "positive" | "negative" | "warning" | "neutral" | "accent" =>
  s === "finalized" || s === "observed" ? "positive" : s === "failed" || s === "rejected" ? "negative" : s === "expired" || s === "blocked" ? "warning" : s === "submitted" || s === "authorized" ? "accent" : "neutral";

export function OrderRow({ o }: { o: Order }) {
  const [open, setOpen] = useState(false);
  const last = o.states[o.states.length - 1];
  const out = o.outcome;
  return (
    <>
      <tr className="hover:bg-white/[0.02]">
        <td className={td}>
          <button type="button" onClick={() => setOpen(!open)} aria-expanded={open} aria-label={`Show state history for ${o.id}`} className="inline-flex items-center gap-1 font-mono text-[12px] text-fg-muted hover:text-fg">
            <ChevronRight className={cn("size-3 transition-transform", open && "rotate-90")} aria-hidden />
            {o.id}
          </button>
        </td>
        <td className={cn(td, "text-fg-muted")}>{utcTime(o.createdMs)}</td>
        <td className={cn(td, "font-sans font-medium")}>{o.symbol}</td>
        <td className={td}>
          <Badge variant={o.side === "buy" ? "positive" : "negative"}>{o.side}</Badge>
        </td>
        <td className={cn(td, "text-fg-muted")}>{o.purpose.replace("exit:", "exit · ").replace(/_/g, " ")}</td>
        <td className={cn(td, "text-right")}>{o.quote ? (o.side === "buy" ? sol(o.quote.amountIn, 3) : `${(Number(o.quote.amountIn) / 1e6).toLocaleString("en-US", { maximumFractionDigits: 2 })} tok`) : "—"}</td>
        <td className={cn(td, "text-right")}>{out?.amountOut && o.side === "sell" ? sol(out.amountOut, 3) : "—"}</td>
        <td className={cn(td, "text-right text-fg-muted")}>{o.quote ? `${o.quote.impactBps} bps` : "—"}</td>
        <td className={td}>{last && <Badge variant={stateVariant(last.state)}>{last.state.replace(/_/g, " ")}</Badge>}</td>
      </tr>
      {open && (
        <tr>
          <td colSpan={9} className="border-b border-line/60 bg-bg/40 px-3 py-2">
            <ol className="flex flex-wrap items-center gap-1.5 text-[11.5px]" aria-label={`State transitions for ${o.id}`}>
              {o.states.map((s, i) => (
                <li key={i} className="flex items-center gap-1.5">
                  {i > 0 && <span aria-hidden className="text-fg-subtle">→</span>}
                  <Badge variant={stateVariant(s.state)}>{s.state.replace(/_/g, " ")}</Badge>
                  <span className="tabular font-mono text-[10.5px] text-fg-subtle">{utcTime(s.tMs)}</span>
                  {s.note && <span className="text-fg-subtle">({s.note})</span>}
                </li>
              ))}
            </ol>
            <p className="mt-1.5 font-mono text-[10.5px] text-fg-subtle">
              simulated · idempotency {o.idempotencyKey} · arrival {utcTime(o.arrivalMs)} (delay {duration(o.arrivalMs - o.createdMs)})
              {out?.venueFee ? ` · venue fee ${sol(out.venueFee, 5)}` : ""}
              {out?.networkFee ? ` · network fee ${sol(out.networkFee, 6)}` : ""}
              {out?.reason ? ` · ${out.reason}` : ""}
            </p>
          </td>
        </tr>
      )}
    </>
  );
}

export function OrdersTable({ orders }: { orders: Order[] }) {
  if (!orders.length) return <p className="py-6 text-center text-[12.5px] text-fg-subtle">No simulated orders yet.</p>;
  return (
    <Table>
      <thead>
        <tr>
          <th className={th}>Order</th>
          <th className={th}>Created</th>
          <th className={th}>Token</th>
          <th className={th}>Side</th>
          <th className={th}>Purpose</th>
          <th className={`${th} text-right`}>In</th>
          <th className={`${th} text-right`}>Proceeds</th>
          <th className={`${th} text-right`}>Impact</th>
          <th className={th}>State</th>
        </tr>
      </thead>
      <tbody>
        {orders.map((o) => (
          <OrderRow key={o.id} o={o} />
        ))}
      </tbody>
    </Table>
  );
}

export function PositionsTable({ positions, nowMs }: { positions: Position[]; nowMs: number }) {
  if (!positions.length) return <p className="py-6 text-center text-[12.5px] text-fg-subtle">No open virtual positions.</p>;
  return (
    <Table>
      <thead>
        <tr>
          <th className={th}>Token</th>
          <th className={`${th} text-right`}>Cost</th>
          <th className={`${th} text-right`}>Entry px</th>
          <th className={`${th} text-right`}>Mark px</th>
          <th className={`${th} text-right`}>Value</th>
          <th className={`${th} text-right`}>Unrealized</th>
          <th className={`${th} text-right`}>Held</th>
          <th className={th}>Mark</th>
        </tr>
      </thead>
      <tbody>
        {positions.map((p) => {
          const u = toBig(p.unrealizedAtomic);
          const cost = toBig(p.costAtomic);
          const ubps = cost > 0n ? Number((u * 10000n) / cost) : 0;
          return (
            <tr key={p.inst}>
              <td className={cn(td, "font-sans font-medium")}>{p.symbol}</td>
              <td className={cn(td, "text-right")}>{sol(p.costAtomic, 3)}</td>
              <td className={cn(td, "text-right font-mono text-[12px]")}>{price(p.entryPrice)}</td>
              <td className={cn(td, "text-right font-mono text-[12px]")}>{price(p.markPrice)}</td>
              <td className={cn(td, "text-right")}>{sol(p.markValueAtomic, 3)}</td>
              <td className={cn(td, "text-right", u > 0n ? "text-positive" : u < 0n ? "text-negative" : "")}>
                {sol(p.unrealizedAtomic, 3, { sign: true })} <span className="text-[11px] opacity-75">({bps(ubps, { sign: true })})</span>
              </td>
              <td className={cn(td, "text-right text-fg-muted")}>{duration(Math.max(0, nowMs - p.entryMs))}</td>
              <td className={td}>
                {p.staleMark ? (
                  <Badge variant="warning" title="No recent price; valuation may be outdated">
                    stale
                  </Badge>
                ) : (
                  <Badge variant="neutral">spot</Badge>
                )}
                {p.exitBlocked && (
                  <Badge variant="negative" className="ml-1" title="Exit attempts failed; awaiting a valid quote">
                    exit blocked
                  </Badge>
                )}
              </td>
            </tr>
          );
        })}
      </tbody>
    </Table>
  );
}

export function LedgerTable({ balances }: { balances: LedgerBalance[] }) {
  const quote = balances.filter((b) => b.asset === "SOL");
  const tokens = balances.filter((b) => b.asset !== "SOL" && b.amount !== "0");
  return (
    <div className="space-y-2">
      <Table>
        <thead>
          <tr>
            <th className={th}>Account</th>
            <th className={`${th} text-right`}>SOL</th>
          </tr>
        </thead>
        <tbody>
          {quote.map((b) => (
            <tr key={b.account}>
              <td className={cn(td, "font-mono text-[12px] text-fg-muted")}>{b.account}</td>
              <td className={cn(td, "text-right")}>{sol(b.amount, 6, { unit: false })}</td>
            </tr>
          ))}
        </tbody>
      </Table>
      {tokens.length > 0 && <p className="text-[11.5px] text-fg-subtle">+ {tokens.length} token-denominated balances (positions and market counter-accounts).</p>}
      <p className="text-[11.5px] text-fg-subtle">Double-entry: every posting balances per asset. “external” is the virtual deposit; it is the negative of starting capital.</p>
    </div>
  );
}
