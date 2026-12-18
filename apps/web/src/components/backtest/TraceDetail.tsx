"use client";
import { useEffect, useRef } from "react";
import { CheckCircle2, CircleHelp, ShieldAlert, ShieldCheck, X, XCircle } from "lucide-react";
import type { DecisionTrace, Order } from "@/lib/types-studio";
import { useApi } from "@/lib/hooks";
import { ns, shortHash, utc } from "@/lib/format";
import { Badge } from "@/components/ui";
import { ErrorState, LoadingBlock } from "@/components/app/States";
import { cn } from "@/lib/cn";
import { DECISION_LABEL, decisionVariant, fmtTraceValue } from "./traceFormat";
import { OrderTimeline } from "./OrderRow";

function TriIcon({ r }: { r: string }) {
  if (r === "true") return <CheckCircle2 className="size-4 text-positive" aria-label="pass" />;
  if (r === "false") return <XCircle className="size-4 text-negative" aria-label="fail" />;
  return <CircleHelp className="size-4 text-warning" aria-label="unknown" />;
}

export function TraceBody({ t, order }: { t: DecisionTrace; order?: Order | null }) {
  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center gap-2">
        <Badge variant={decisionVariant(t.decision)}>{DECISION_LABEL[t.decision] ?? t.decision}</Badge>
        <span className="font-mono text-[11.5px] text-fg-muted">{t.symbol}</span>
        <span className="font-mono text-[11px] text-fg-subtle">{utc(t.tMs)} UTC (replay clock)</span>
      </div>
      <p className="text-[13px] text-fg">{t.summary}</p>

      <section>
        <h3 className="mb-2 text-[11px] font-semibold uppercase tracking-[0.12em] text-fg-subtle">Rule evaluation</h3>
        {t.rules.length === 0 ? (
          <p className="text-[12.5px] text-fg-subtle">No rules evaluated for this event.</p>
        ) : (
          <ul className="space-y-1.5">
            {t.rules.map((r) => (
              <li key={r.ruleId} className={cn("rounded-lg border px-3 py-2", r.result === "true" ? "border-positive/20" : r.result === "false" ? "border-negative/20" : "border-warning/25")}>
                <div className="flex items-start gap-2">
                  <TriIcon r={r.result} />
                  <div className="min-w-0 flex-1">
                    <p className="text-[12.5px] text-fg">{r.description}</p>
                    <p className="mt-0.5 font-mono text-[11px] text-fg-muted">
                      observed <span className="text-fg">{fmtTraceValue(r.left, r.description)}</span> vs threshold <span className="text-fg">{fmtTraceValue(r.right, r.description)}</span> → <span className={r.result === "true" ? "text-positive" : r.result === "false" ? "text-negative" : "text-warning"}>{r.result}</span>
                    </p>
                  </div>
                  <span className="font-mono text-[10px] text-fg-subtle">{r.ruleId}</span>
                </div>
              </li>
            ))}
          </ul>
        )}
      </section>

      {t.features.length > 0 && (
        <section>
          <h3 className="mb-2 text-[11px] font-semibold uppercase tracking-[0.12em] text-fg-subtle">Feature snapshot at decision time</h3>
          <dl className="grid grid-cols-[minmax(0,1fr)_auto] gap-x-4 gap-y-1 text-[12.5px]">
            {t.features.map((f, i) => (
              <div key={i} className="contents">
                <dt className="text-fg-muted">{f.feature}</dt>
                <dd className={cn("tabular text-right font-mono text-[12px]", f.value === null ? "text-warning" : "text-fg")}>{fmtTraceValue(f.value, f.feature)}</dd>
              </div>
            ))}
          </dl>
        </section>
      )}

      <section>
        <h3 className="mb-2 text-[11px] font-semibold uppercase tracking-[0.12em] text-fg-subtle">Risk engine</h3>
        {t.risk ? (
          <div className={cn("rounded-lg border px-3 py-2", t.risk.allowed ? "border-positive/25 bg-positive-soft/40" : "border-negative/25 bg-negative-soft/40")}>
            <p className="flex items-center gap-2 text-[12.5px] font-medium text-fg">
              {t.risk.allowed ? <ShieldCheck className="size-4 text-positive" aria-hidden /> : <ShieldAlert className="size-4 text-negative" aria-hidden />}
              {t.risk.allowed ? "Allowed" : "Vetoed"}
              {t.risk.code && <span className="font-mono text-[11px] text-fg-muted">{t.risk.code}</span>}
            </p>
            <p className="mt-0.5 text-[12.5px] text-fg-muted">{t.risk.message}</p>
            {t.risk.evidence.length > 0 && (
              <dl className="mt-1.5 grid grid-cols-[minmax(0,1fr)_auto] gap-x-4 gap-y-0.5 font-mono text-[11px]">
                {t.risk.evidence.map(([k, v], i) => (
                  <div key={i} className="contents">
                    <dt className="text-fg-subtle">{k}</dt>
                    <dd className="text-right text-fg-muted">{v}</dd>
                  </div>
                ))}
              </dl>
            )}
          </div>
        ) : (
          <p className="text-[12.5px] text-fg-subtle">Not reached — no order intent was produced for this decision.</p>
        )}
      </section>

      {order && (
        <section>
          <h3 className="mb-2 text-[11px] font-semibold uppercase tracking-[0.12em] text-fg-subtle">Order {order.id} (simulated)</h3>
          <OrderTimeline o={order} />
        </section>
      )}

      <section className="border-t border-line pt-3">
        <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-1 font-mono text-[11px]">
          <dt className="text-fg-subtle">trace</dt>
          <dd className="text-fg-muted">{t.id}</dd>
          <dt className="text-fg-subtle">event seq</dt>
          <dd className="text-fg-muted">{t.eventSeq}</dd>
          <dt className="text-fg-subtle">strategy</dt>
          <dd className="truncate text-fg-muted" title={t.strategyHash}>
            {shortHash(t.strategyHash, 12)}
          </dd>
          <dt className="text-fg-subtle">eval time</dt>
          <dd className="text-fg-muted">{t.evalNs !== null ? `${ns(t.evalNs)} (wall clock, excluded from hashes)` : "—"}</dd>
          {t.orderId && (
            <>
              <dt className="text-fg-subtle">order</dt>
              <dd className="text-fg-muted">{t.orderId}</dd>
            </>
          )}
        </dl>
      </section>
    </div>
  );
}

/** Side drawer that loads a decision trace by `<runId>:<traceId>` (deep-linkable). */
export function TraceDrawer({ decisionId, onClose, orders }: { decisionId: string | null; onClose: () => void; orders?: Order[] }) {
  const { data, error, loading } = useApi<{ decision: DecisionTrace; source: string; runId: string }>(decisionId ? `/decisions/${encodeURIComponent(decisionId)}` : null);
  const closeRef = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (!decisionId) return;
    closeRef.current?.focus();
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [decisionId, onClose]);
  if (!decisionId) return null;
  const t = data?.decision;
  const order = t?.orderId ? orders?.find((o) => o.id === t.orderId) : null;
  return (
    <div className="fixed inset-0 z-50" role="dialog" aria-modal="true" aria-label="Decision trace">
      <button type="button" className="absolute inset-0 bg-black/60 backdrop-blur-[2px]" aria-label="Close trace" onClick={onClose} tabIndex={-1} />
      <aside className="absolute inset-y-0 right-0 flex w-full max-w-[520px] flex-col border-l border-line-strong bg-surface shadow-2xl">
        <header className="flex items-center justify-between border-b border-line px-4 py-3">
          <div>
            <h2 className="text-[14px] font-semibold">Decision trace</h2>
            <p className="font-mono text-[11px] text-fg-subtle">{decisionId}</p>
          </div>
          <button ref={closeRef} type="button" onClick={onClose} className="rounded-md p-1.5 text-fg-muted hover:bg-white/5 hover:text-fg" aria-label="Close trace">
            <X className="size-4" />
          </button>
        </header>
        <div className="min-h-0 flex-1 overflow-y-auto p-4">
          {loading && !t && <LoadingBlock label="Loading trace…" />}
          {error && <ErrorState error={error} />}
          {t && <TraceBody t={t} order={order} />}
        </div>
        <footer className="border-t border-line px-4 py-2 text-[11px] text-fg-subtle">Evidence comes from the deterministic engine, not from a language model. Synthetic demo data.</footer>
      </aside>
    </div>
  );
}
