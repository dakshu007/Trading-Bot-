"use client";
import { Fragment, useState } from "react";
import { ChevronRight } from "lucide-react";
import type { Order } from "@/lib/types-studio";
import { duration, int, sol, utcTime } from "@/lib/format";
import { Badge } from "@/components/ui";
import { td } from "@/components/app/Page";
import { cn } from "@/lib/cn";
import { STATE_LABEL } from "./traceFormat";

export function outcomeBadge(o: Order) {
  const oc = o.outcome;
  if (!oc) return <Badge variant="warning">Pending</Badge>;
  if (oc.outcome === "filled") return <Badge variant="positive">Filled</Badge>;
  if (oc.outcome === "failed") return <Badge variant="negative">Failed</Badge>;
  return <Badge variant="warning">Expired</Badge>;
}

export function OrderTimeline({ o }: { o: Order }) {
  const oc = o.outcome;
  const t0 = o.states[0]?.tMs ?? o.createdMs;
  const isBuy = o.side === "buy";
  return (
    <div className="grid gap-4 md:grid-cols-2">
      <ol className="relative space-y-2 border-l border-line pl-4" aria-label="State transitions">
        {o.states.map((s, i) => {
          const bad = ["failed", "expired", "rejected", "blocked"].includes(s.state);
          return (
            <li key={i} className="relative">
              <span className={cn("absolute -left-[21px] top-1 size-2.5 rounded-full ring-2 ring-surface", bad ? "bg-negative" : i === o.states.length - 1 ? "bg-positive" : "bg-accent/70")} aria-hidden />
              <p className="text-[12.5px] text-fg">
                {STATE_LABEL[s.state] ?? s.state} <span className="font-mono text-[10.5px] text-fg-subtle">+{duration(s.tMs - t0)}</span>
              </p>
              {s.note && <p className="text-[11.5px] text-fg-muted">{s.note}</p>}
            </li>
          );
        })}
      </ol>
      <dl className="grid h-fit grid-cols-[minmax(0,1fr)_auto] gap-x-4 gap-y-1 text-[12px]">
        <dt className="text-fg-muted">Quote in</dt>
        <dd className="tabular text-right">{isBuy ? sol(o.quote.amountIn, 4) : `${int(Number(o.quote.amountIn))} base units`}</dd>
        <dt className="text-fg-muted">Expected out</dt>
        <dd className="tabular text-right">{isBuy ? `${int(Number(o.quote.expectedOut))} base units` : sol(o.quote.expectedOut, 4)}</dd>
        <dt className="text-fg-muted">Min out (slippage guard)</dt>
        <dd className="tabular text-right">{isBuy ? `${int(Number(o.quote.minOut))} base units` : sol(o.quote.minOut, 4)}</dd>
        <dt className="text-fg-muted">Expected impact · venue fee</dt>
        <dd className="tabular text-right">
          {(o.quote.impactBps / 100).toFixed(2)}% · {(o.quote.feeBps / 100).toFixed(2)}%
        </dd>
        <dt className="text-fg-muted">Simulated delay</dt>
        <dd className="tabular text-right">{duration(o.arrivalMs - o.createdMs)}</dd>
        {oc?.outcome === "filled" && (
          <>
            <dt className="text-fg-muted">Actual out</dt>
            <dd className="tabular text-right">{isBuy ? `${int(Number(oc.amountOut))} base units` : sol(oc.amountOut, 4)}</dd>
            <dt className="text-fg-muted">Venue fee</dt>
            <dd className="tabular text-right">{isBuy ? sol(oc.venueFee, 6) : `${int(Number(oc.venueFee))} base units`}</dd>
            <dt className="text-fg-muted">Network fee</dt>
            <dd className="tabular text-right">{sol(oc.networkFee, 6)}</dd>
          </>
        )}
        {oc && oc.outcome !== "filled" && (
          <>
            <dt className="text-fg-muted">Reason</dt>
            <dd className="text-right font-mono text-[11px] text-negative">{oc.reason}</dd>
            {"networkFee" in oc && (
              <>
                <dt className="text-fg-muted">Network fee (still paid)</dt>
                <dd className="tabular text-right">{sol(oc.networkFee, 6)}</dd>
              </>
            )}
          </>
        )}
        <dt className="text-fg-muted">Idempotency key</dt>
        <dd className="truncate text-right font-mono text-[10.5px] text-fg-subtle" title={o.idempotencyKey}>
          {o.idempotencyKey}
        </dd>
      </dl>
    </div>
  );
}

/** Expandable order table row. */
export function OrderRow({ o, onTrace, showRun }: { o: Order; onTrace?: (o: Order) => void; showRun?: boolean }) {
  const [open, setOpen] = useState(false);
  const cols = showRun ? 9 : 8;
  return (
    <Fragment>
      <tr className={cn("cursor-pointer hover:bg-white/[0.02]", open && "bg-white/[0.02]")} onClick={() => setOpen((x) => !x)}>
        <td className={td}>
          <button type="button" aria-expanded={open} aria-label={`${open ? "Collapse" : "Expand"} order ${o.id}`} onClick={(e) => { e.stopPropagation(); setOpen((x) => !x); }} className="rounded p-0.5 text-fg-muted hover:text-fg">
            <ChevronRight className={cn("size-3.5 transition-transform", open && "rotate-90")} />
          </button>
        </td>
        <td className={cn(td, "font-mono text-[11.5px] text-fg-muted")}>{utcTime(o.createdMs)}</td>
        {showRun && (
          <td className={cn(td, "max-w-[180px] truncate")}>
            <Badge variant={o.source === "paper" ? "accent" : "neutral"}>{o.source === "paper" ? "Demo replay" : "Backtest"}</Badge> <span className="text-[12px] text-fg-muted">{o.runName}</span>
          </td>
        )}
        <td className={cn(td, "font-mono font-medium")}>{o.symbol}</td>
        <td className={td}>
          <span className={o.side === "buy" ? "text-positive" : "text-negative"}>{o.side.toUpperCase()}</span>
        </td>
        <td className={cn(td, "text-fg-muted")}>{o.purpose.replace("exit:", "exit · ").replace(/_/g, " ")}</td>
        <td className={cn(td, "text-right")}>{o.side === "buy" ? sol(o.quote.amountIn, 3) : o.outcome?.outcome === "filled" ? sol(o.outcome.amountOut, 3) : "—"}</td>
        <td className={td}>{outcomeBadge(o)}</td>
        <td className={cn(td, "text-right")}>
          {onTrace && (
            <button type="button" onClick={(e) => { e.stopPropagation(); onTrace(o); }} className="rounded px-1.5 py-0.5 font-mono text-[11px] text-accent hover:bg-accent-soft">
              {o.traceId}
            </button>
          )}
        </td>
      </tr>
      {open && (
        <tr>
          <td colSpan={cols} className="border-b border-line/60 bg-bg/40 px-4 py-3">
            <OrderTimeline o={o} />
          </td>
        </tr>
      )}
    </Fragment>
  );
}

export function OrderHead({ showRun }: { showRun?: boolean }) {
  const th = "whitespace-nowrap border-b border-line px-3 py-2 text-[11px] font-medium uppercase tracking-[0.08em] text-fg-subtle";
  return (
    <thead>
      <tr>
        <th className={th}>
          <span className="sr-only">Expand</span>
        </th>
        <th className={th}>Created (UTC)</th>
        {showRun && <th className={th}>Run</th>}
        <th className={th}>Token</th>
        <th className={th}>Side</th>
        <th className={th}>Purpose</th>
        <th className={cn(th, "text-right")}>Amount</th>
        <th className={th}>Outcome</th>
        <th className={cn(th, "text-right")}>Trace</th>
      </tr>
    </thead>
  );
}
