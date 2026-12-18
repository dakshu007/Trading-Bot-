"use client";
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { useEffect, useMemo, useState } from "react";
import { Ban, Download, ExternalLink, FlaskConical } from "lucide-react";
import { api, apiUrl, authHeader, ApiError } from "@/lib/api";
import { useApi } from "@/lib/hooks";
import { bps, duration, int, ns, num, pct, price, shortHash, sol, solNum, tone, utc, utcTime } from "@/lib/format";
import type { BacktestJob, DecisionTrace, RunResult } from "@/lib/types-studio";
import { Badge, Button } from "@/components/ui";
import { KV, PageBody, PageHeader, Panel, Segmented, Stat, SyntheticNotice, Table, td, th } from "@/components/app/Page";
import { Histogram, LineChart } from "@/components/app/Charts";
import { EmptyState, ErrorState, LoadingBlock } from "@/components/app/States";
import { cn } from "@/lib/cn";
import { OrderHead, OrderRow } from "./OrderRow";
import { TraceDrawer } from "./TraceDetail";
import { DECISION_LABEL, decisionVariant } from "./traceFormat";

type Tab = "overview" | "trades" | "decisions" | "orders" | "config";

function Overview({ r, onTrace }: { r: RunResult; onTrace: (traceId: string) => void }) {
  const m = r.metrics;
  const start = solNum(m.startEquityAtomic);
  const equity = useMemo(() => r.equity.map((p) => ({ t: p.tMs, v: solNum(p.equityAtomic) })), [r.equity]);
  const dd = useMemo(() => r.equity.map((p) => ({ t: p.tMs, v: -p.drawdownBps / 100 })), [r.equity]);
  const bins = m.returnHistogram.map((b) => ({ lo: b.fromBps, hi: b.toBps, count: b.count }));
  const noTrades = m.closedTrades === 0;
  const fees = BigInt(m.venueFeesAtomic) + BigInt(m.networkFeesAtomic);
  const markers = [
    { t: r.warmupEndMs, label: "warm-up end", color: "var(--color-fg-subtle)" },
    ...(r.inSample && r.outOfSample ? [{ t: r.outOfSample.fromMs, label: "out-of-sample →" }] : []),
  ];
  return (
    <div className="space-y-6">
      <div className="grid grid-cols-2 gap-3 md:grid-cols-4">
        <Stat label="Net P&L" value={sol(m.netPnlAtomic, 3, { sign: true })} sub={bps(m.netReturnBps, { sign: true })} tone={tone(Number(m.netPnlAtomic))} hint="Ending equity − starting virtual capital, after all fees. Open positions marked at spot, not liquidated." />
        <Stat label="Gross P&L" value={sol(m.grossPnlAtomic, 3, { sign: true })} sub="before fees" />
        <Stat label="Fees paid" value={sol(fees.toString(), 4)} sub={`venue ${sol(m.venueFeesAtomic, 3, { unit: false })} · network ${sol(m.networkFeesAtomic, 4, { unit: false })}`} />
        <Stat label="Closed trades" value={int(m.closedTrades)} sub={noTrades ? "no closed trades" : `${m.wins} won · ${m.losses} lost`} />
        <Stat label="Win rate" value={pct(m.winRate, 0)} sub={m.winRate === null ? "undefined without trades" : "closed trades only"} />
        <Stat label="Profit factor" value={m.profitFactor === null ? "—" : num(m.profitFactor, 2)} sub={m.profitFactor === null ? "undefined (no losses or no trades)" : "gross wins ÷ gross losses"} />
        <Stat label="Max drawdown" value={bps(m.maxDrawdownBps)} tone={m.maxDrawdownBps > 1000 ? "neg" : "flat"} sub="peak-to-trough equity" />
        <Stat
          label="Sharpe / Sortino"
          value={m.sharpePerSample === null ? "—" : `${num(m.sharpePerSample, 3)} / ${m.sortinoPerSample === null ? "—" : num(m.sortinoPerSample, 3)}`}
          sub={m.sharpePerSample === null ? "insufficient samples" : `per ${duration(m.sampleIntervalMs)} sample, not annualized`}
          hint="Computed on regularly sampled equity returns with zero risk-free rate. Not annualized; null when the sample is too small or variance is zero."
        />
      </div>

      <Panel title="Equity" description={`Virtual equity in SOL, sampled every ${duration(r.config.equitySampleMs)}. Dashed line: starting capital.`}>
        <LineChart data={equity} baseline={start} height={240} markers={markers} format={(v) => `${v.toFixed(3)} SOL`} formatT={(t) => utcTime(t).slice(0, 5)} summary={`Equity from ${start.toFixed(2)} to ${solNum(m.endEquityAtomic).toFixed(2)} SOL over the run; max drawdown ${bps(m.maxDrawdownBps)}.`} />
      </Panel>

      <div className="grid gap-4 lg:grid-cols-2">
        <Panel title="Drawdown" description="Decline from the running equity peak.">
          <LineChart data={dd} height={150} color="var(--color-negative)" area negativeArea format={(v) => `${v.toFixed(2)}%`} formatT={(t) => utcTime(t).slice(0, 5)} summary={`Drawdown over time; worst ${bps(m.maxDrawdownBps)}.`} />
        </Panel>
        <Panel title="Distribution of trade returns" description={noTrades ? undefined : `${m.closedTrades} closed trades · avg ${bps(m.avgTradeBps, { sign: true })} · best ${bps(m.bestTradeBps, { sign: true })} · worst ${bps(m.worstTradeBps, { sign: true })}`}>
          {noTrades ? (
            <p className="py-10 text-center text-[12.5px] text-fg-subtle">No closed trades — there is no return distribution to show.</p>
          ) : (
            <>
              <Histogram bins={bins} height={130} summary={`Histogram of ${m.closedTrades} trade returns.`} labelFor={(lo, hi) => (lo <= -10000 ? `≤ ${bps(hi)}` : hi >= 1_000_000 ? `≥ ${bps(lo, { sign: true })}` : `${bps(lo)} to ${bps(hi)}`)} />
              <div className="mt-1 flex justify-between font-mono text-[10px] text-fg-subtle">
                <span>{bins[0] ? (bins[0].lo <= -10000 ? `≤ ${bps(bins[0].hi)}` : bps(bins[0].lo)) : ""}</span>
                <span>0%</span>
                <span>{bins[bins.length - 1] ? (bins[bins.length - 1]!.hi >= 1_000_000 ? `≥ ${bps(bins[bins.length - 1]!.lo, { sign: true })}` : bps(bins[bins.length - 1]!.hi)) : ""}</span>
              </div>
            </>
          )}
        </Panel>
      </div>

      <div className="grid gap-4 lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
        <Panel title="In-sample vs out-of-sample" description="Chronological split of the evaluation interval. A single backtest selects nothing, so this split is disclosure, not validation." bodyClassName="p-0">
          <Table>
            <thead>
              <tr>
                <th className={th}>Partition</th>
                <th className={th}>Window (UTC)</th>
                <th className={cn(th, "text-right")}>Trades</th>
                <th className={cn(th, "text-right")}>Net P&amp;L</th>
                <th className={cn(th, "text-right")}>Return</th>
                <th className={cn(th, "text-right")}>Win rate</th>
                <th className={cn(th, "text-right")}>Max DD</th>
              </tr>
            </thead>
            <tbody>
              {[r.inSample, r.outOfSample].map((p, i) =>
                p ? (
                  <tr key={p.name}>
                    <td className={td}>{i === 0 ? "In-sample" : "Out-of-sample"}</td>
                    <td className={cn(td, "font-mono text-[11px] text-fg-muted")}>
                      {utcTime(p.fromMs).slice(0, 5)}–{utcTime(p.toMs).slice(0, 5)}
                    </td>
                    <td className={cn(td, "text-right")}>{p.closedTrades}</td>
                    <td className={cn(td, "text-right", tone(Number(p.netPnlAtomic)) === "pos" ? "text-positive" : tone(Number(p.netPnlAtomic)) === "neg" ? "text-negative" : "")}>{sol(p.netPnlAtomic, 3, { sign: true })}</td>
                    <td className={cn(td, "text-right")}>{bps(p.returnBps, { sign: true })}</td>
                    <td className={cn(td, "text-right")}>{pct(p.winRate, 0)}</td>
                    <td className={cn(td, "text-right")}>{bps(p.maxDrawdownBps)}</td>
                  </tr>
                ) : null,
              )}
              <tr className="text-fg-muted">
                <td className={td}>Benchmark</td>
                <td className={cn(td, "text-[12px]")} colSpan={3}>
                  {m.benchmarkLabel}
                </td>
                <td className={cn(td, "text-right")}>{bps(m.benchmarkReturnBps, { sign: true })}</td>
                <td className={td} colSpan={2} />
              </tr>
            </tbody>
          </Table>
        </Panel>
        <Panel title="Execution quality" description="Simulated order lifecycle against fixture pools.">
          <KV
            items={[
              ["Order intents", int(m.orders)],
              ["Filled", int(m.fills)],
              ["Failed (fee still paid)", int(m.failed)],
              ["Expired (quote too old)", int(m.expired)],
              ["Unresolved at end", int(m.unresolved)],
              ["Fill rate", pct(m.fillRate, 1)],
              ["Avg. signal → fill delay", m.avgFillDelayMs === null ? "—" : duration(m.avgFillDelayMs)],
              ["Turnover", sol(m.turnoverAtomic, 2)],
              ["Time in market", bps(m.timeInMarketBps)],
              ["Avg. holding time", m.avgHoldMs === null ? "—" : duration(m.avgHoldMs)],
            ]}
          />
          {r.riskBlocks.length > 0 && (
            <div className="mt-4 border-t border-line pt-3">
              <p className="mb-1.5 text-[11px] font-semibold uppercase tracking-[0.12em] text-fg-subtle">Risk vetoes</p>
              <ul className="space-y-1 text-[12.5px]">
                {r.riskBlocks.map(([code, n]) => (
                  <li key={code} className="flex justify-between gap-3">
                    <span className="font-mono text-[11.5px] text-fg-muted">{code}</span>
                    <span className="tabular">{int(n)}</span>
                  </li>
                ))}
              </ul>
            </div>
          )}
        </Panel>
      </div>

      {r.openPositions.length > 0 && (
        <Panel title={`Open at end of run (${r.openPositions.length})`} description="Marked at the last spot price, not liquidated. A hypothetical exit could realise less, or fail in an illiquid pool." bodyClassName="p-0">
          <Table>
            <thead>
              <tr>
                <th className={th}>Token</th>
                <th className={th}>Entered (UTC)</th>
                <th className={cn(th, "text-right")}>Cost</th>
                <th className={cn(th, "text-right")}>Mark value</th>
                <th className={cn(th, "text-right")}>Unrealized</th>
                <th className={th}>Mark</th>
              </tr>
            </thead>
            <tbody>
              {r.openPositions.map((p) => (
                <tr key={p.entryOrder ?? p.inst}>
                  <td className={cn(td, "font-mono")}>{p.symbol}</td>
                  <td className={cn(td, "font-mono text-[11.5px] text-fg-muted")}>{utcTime(p.entryMs)}</td>
                  <td className={cn(td, "text-right")}>{sol(p.costAtomic, 4)}</td>
                  <td className={cn(td, "text-right")}>{sol(p.markValueAtomic, 4)}</td>
                  <td className={cn(td, "text-right", tone(Number(p.unrealizedAtomic)) === "pos" ? "text-positive" : "text-negative")}>{sol(p.unrealizedAtomic, 4, { sign: true })}</td>
                  <td className={td}>{p.staleMark ? <Badge variant="warning">Stale</Badge> : <span className="text-[12px] text-fg-muted">{price(p.markPrice)} SOL</span>}</td>
                </tr>
              ))}
            </tbody>
          </Table>
        </Panel>
      )}

      <Panel title="How these numbers are defined">
        <ul className="list-disc space-y-1 pl-4 text-[12.5px] text-fg-muted marker:text-fg-subtle">
          {m.definitions.map((d, i) => (
            <li key={i}>{d}</li>
          ))}
        </ul>
        {r.trades.length > 0 && (
          <button type="button" onClick={() => onTrace(r.orders.find((o) => o.id === r.trades[0]!.entryOrder)?.traceId ?? "")} className="mt-3 text-[12px] text-accent hover:underline">
            Inspect the evidence behind the first trade →
          </button>
        )}
      </Panel>
    </div>
  );
}

function Trades({ r, onTrace }: { r: RunResult; onTrace: (traceId: string) => void }) {
  if (r.trades.length === 0) return <EmptyState title="No closed trades" body="The strategy never completed an entry and exit in this run. That is a valid result — no metrics are invented for it." />;
  const traceOf = (orderId: string) => r.orders.find((o) => o.id === orderId)?.traceId;
  return (
    <Panel title={`Closed trades (${r.trades.length})`} description="Each P&L includes venue and network fees. Prices are synthetic." bodyClassName="p-0">
      <Table>
        <thead>
          <tr>
            <th className={th}>Token</th>
            <th className={th}>Entry → exit (UTC)</th>
            <th className={cn(th, "text-right")}>Held</th>
            <th className={cn(th, "text-right")}>Entry price</th>
            <th className={cn(th, "text-right")}>Exit price</th>
            <th className={cn(th, "text-right")}>Cost</th>
            <th className={cn(th, "text-right")}>Fees</th>
            <th className={cn(th, "text-right")}>P&amp;L</th>
            <th className={cn(th, "text-right")}>Return</th>
            <th className={th}>Exit reason</th>
            <th className={th}>Evidence</th>
          </tr>
        </thead>
        <tbody>
          {r.trades.map((t) => {
            const tt = tone(Number(t.pnlAtomic));
            const et = traceOf(t.entryOrder);
            const xt = traceOf(t.exitOrder);
            return (
              <tr key={t.entryOrder} className="hover:bg-white/[0.02]">
                <td className={cn(td, "font-mono font-medium")}>{t.symbol}</td>
                <td className={cn(td, "font-mono text-[11.5px] text-fg-muted")}>
                  {utcTime(t.entryMs)} → {utcTime(t.exitMs)}
                </td>
                <td className={cn(td, "text-right")}>{duration(t.exitMs - t.entryMs)}</td>
                <td className={cn(td, "text-right font-mono text-[11.5px]")}>{price(t.entryPrice)}</td>
                <td className={cn(td, "text-right font-mono text-[11.5px]")}>{price(t.exitPrice)}</td>
                <td className={cn(td, "text-right")}>{sol(t.costAtomic, 3)}</td>
                <td className={cn(td, "text-right text-fg-muted")}>{sol(t.feesAtomic, 4)}</td>
                <td className={cn(td, "text-right", tt === "pos" ? "text-positive" : tt === "neg" ? "text-negative" : "")}>{sol(t.pnlAtomic, 4, { sign: true })}</td>
                <td className={cn(td, "text-right", tt === "pos" ? "text-positive" : tt === "neg" ? "text-negative" : "")}>{bps(t.returnBps, { sign: true })}</td>
                <td className={td}>
                  <Badge variant={t.exitReason === "take_profit" ? "positive" : t.exitReason.includes("stop") ? "negative" : "neutral"}>{t.exitReason.replace(/_/g, " ")}</Badge>
                </td>
                <td className={cn(td, "space-x-1")}>
                  {et && (
                    <button type="button" onClick={() => onTrace(et)} className="rounded px-1.5 py-0.5 text-[11px] text-accent hover:bg-accent-soft">
                      entry
                    </button>
                  )}
                  {xt && (
                    <button type="button" onClick={() => onTrace(xt)} className="rounded px-1.5 py-0.5 text-[11px] text-accent hover:bg-accent-soft">
                      exit
                    </button>
                  )}
                </td>
              </tr>
            );
          })}
        </tbody>
      </Table>
    </Panel>
  );
}

function Decisions({ r, onTrace }: { r: RunResult; onTrace: (traceId: string) => void }) {
  const [filter, setFilter] = useState<"all" | "enter" | "exit" | "blocked" | "skip" | "info">("all");
  const list = useMemo(
    () =>
      r.traces.filter((t) => {
        if (filter === "all") return true;
        if (filter === "skip") return t.decision.startsWith("skip");
        return t.decision === filter;
      }),
    [r.traces, filter],
  );
  const shown = list.slice(0, 400);
  return (
    <Panel
      title="Decision timeline"
      description={`${r.traces.length.toLocaleString()} traces kept. Orders, risk blocks and lifecycle events keep full evidence; ordinary skips are sampled 1 in ${r.config.skipTraceEvery.toLocaleString()} (counted in full: ${int((r.counters.skipFalse ?? 0) + (r.counters.skipUnknown ?? 0))}).`}
      actions={
        <Segmented
          label="Filter decisions"
          value={filter}
          onChange={setFilter}
          options={[
            { value: "all", label: "All" },
            { value: "enter", label: "Entries" },
            { value: "exit", label: "Exits" },
            { value: "blocked", label: "Blocked" },
            { value: "skip", label: "Skips" },
            { value: "info", label: "Lifecycle" },
          ]}
        />
      }
      bodyClassName="p-0"
    >
      {shown.length === 0 ? (
        <p className="p-6 text-center text-[12.5px] text-fg-subtle">No decisions of this kind.</p>
      ) : (
        <ul className="divide-y divide-line/60">
          {shown.map((t: DecisionTrace) => (
            <li key={t.id}>
              <button type="button" onClick={() => onTrace(t.id)} className="flex w-full items-center gap-3 px-4 py-2 text-left hover:bg-white/[0.02] focus-visible:bg-white/[0.03]">
                <span className="w-[68px] shrink-0 font-mono text-[11px] text-fg-subtle">{utcTime(t.tMs)}</span>
                <Badge variant={decisionVariant(t.decision)} className="w-[118px] justify-center">
                  {DECISION_LABEL[t.decision] ?? t.decision}
                </Badge>
                <span className="w-14 shrink-0 font-mono text-[12px] text-fg">{t.symbol}</span>
                <span className="min-w-0 flex-1 truncate text-[12.5px] text-fg-muted">{t.summary}</span>
                {t.risk?.code && <span className="hidden font-mono text-[10.5px] text-negative md:inline">{t.risk.code}</span>}
                <span className="font-mono text-[10.5px] text-fg-subtle">{t.id}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
      {list.length > shown.length && <p className="border-t border-line px-4 py-2 text-[11.5px] text-fg-subtle">Showing first {shown.length} of {list.length}. Export the run for the complete trace set.</p>}
    </Panel>
  );
}

function Config({ r, job }: { r: RunResult; job: BacktestJob }) {
  const meta = useApi<{ dataset: { id: string; version: string; source: string; orderingQuality: string; license: string; universeRule: string; missingIntervals: { venue: string; startMs: number; endMs: number; reason: string }[]; notes: string[] } }>("/meta");
  const ds = meta.data?.dataset;
  return (
    <div className="grid gap-4 lg:grid-cols-2">
      <Panel title="Run configuration">
        <KV
          items={[
            ["Mode", r.modeLabel],
            ["Strategy", `${job.summary.strategyName} v${job.summary.version}`],
            ["Initial virtual capital", sol(r.config.initialCapitalAtomic, 2)],
            ["Cost profile", r.config.costProfileId],
            ["Seed", String(r.config.seed)],
            ["Warm-up", duration(r.config.warmupMs)],
            ["In-sample share", bps(r.config.inSampleBps, { dp: 0 })],
            ["Latency override", r.config.latencyOverrideMs === null ? "profile default" : `${r.config.latencyOverrideMs} ms`],
            ["Failure override", r.config.failureOverridePpm === null ? "profile default" : `${(r.config.failureOverridePpm / 10_000).toFixed(2)}%`],
            ["Interval (UTC)", `${utc(r.intervalStartMs, { seconds: false })} → ${utcTime(r.intervalEndMs).slice(0, 5)}`],
            ["Engine", r.engineVersion],
            ["Replay throughput", `${int(r.eventsPerSec)} events/s · ${r.wallMs} ms wall`],
          ]}
        />
      </Panel>
      <Panel title="Reproducibility hashes" description="Same inputs, seed and engine ⇒ identical decision and ledger hashes. Wall-clock timings are excluded.">
        <dl className="space-y-2">
          {Object.entries(r.hashes).map(([k, v]) => (
            <div key={k}>
              <dt className="text-[11px] uppercase tracking-[0.1em] text-fg-subtle">{k}</dt>
              <dd className="break-all font-mono text-[11.5px] text-fg-muted">{v}</dd>
            </div>
          ))}
        </dl>
        <p className="mt-3 text-[12px] text-fg-muted">Ledger: {r.ledgerEntries} balanced entries.</p>
      </Panel>
      <Panel title="Dataset">
        {ds ? (
          <div className="space-y-3">
            <KV
              items={[
                ["Dataset", `${ds.id} (${ds.version})`],
                ["Source", ds.source],
                ["Ordering", ds.orderingQuality],
                ["Universe", ds.universeRule],
                ["License", ds.license],
              ]}
            />
            {ds.missingIntervals.length > 0 && (
              <div>
                <p className="mb-1 text-[11px] font-semibold uppercase tracking-[0.12em] text-warning">Known gaps</p>
                <ul className="space-y-1 text-[12px] text-fg-muted">
                  {ds.missingIntervals.map((g, i) => (
                    <li key={i}>
                      <span className="font-mono text-[11px]">{g.venue}</span> {utcTime(g.startMs)}–{utcTime(g.endMs)} UTC: {g.reason}. New entries on that venue are blocked while data is incomplete.
                    </li>
                  ))}
                </ul>
              </div>
            )}
          </div>
        ) : (
          <LoadingBlock />
        )}
      </Panel>
      <Panel title="Simulator limitations">
        <ul className="list-disc space-y-1 pl-4 text-[12.5px] text-fg-muted marker:text-fg-subtle">
          {r.limitations.map((l, i) => (
            <li key={i}>{l}</li>
          ))}
        </ul>
      </Panel>
      {r.latency.length > 0 && (
        <Panel title="Engine stage timings (this run)" description="In-process wall-clock timings on this machine. Not on-chain latency." className="lg:col-span-2" bodyClassName="p-0">
          <Table>
            <thead>
              <tr>
                <th className={th}>Stage</th>
                <th className={cn(th, "text-right")}>Samples</th>
                <th className={cn(th, "text-right")}>p50</th>
                <th className={cn(th, "text-right")}>p95</th>
                <th className={cn(th, "text-right")}>p99</th>
                <th className={cn(th, "text-right")}>p99.9</th>
                <th className={cn(th, "text-right")}>max</th>
              </tr>
            </thead>
            <tbody>
              {r.latency.map((l) => (
                <tr key={l.stage}>
                  <td className={cn(td, "font-mono text-[12px]")}>{l.stage}</td>
                  <td className={cn(td, "text-right")}>{int(l.samples)}</td>
                  <td className={cn(td, "text-right")}>{ns(l.p50Ns)}</td>
                  <td className={cn(td, "text-right")}>{ns(l.p95Ns)}</td>
                  <td className={cn(td, "text-right")}>{ns(l.p99Ns)}</td>
                  <td className={cn(td, "text-right")}>{ns(l.p999Ns)}</td>
                  <td className={cn(td, "text-right")}>{ns(l.maxNs)}</td>
                </tr>
              ))}
            </tbody>
          </Table>
        </Panel>
      )}
    </div>
  );
}

export function BacktestDetail({ id }: { id: string }) {
  const router = useRouter();
  const params = useSearchParams();
  const [polling, setPolling] = useState(true);
  const job = useApi<BacktestJob>(`/backtests/${id}`, { pollMs: polling ? 700 : undefined });
  const [tab, setTab] = useState<Tab>("overview");
  const [cancelErr, setCancelErr] = useState<ApiError | null>(null);
  const [exporting, setExporting] = useState(false);
  const trace = params.get("trace");

  const j = job.data;
  useEffect(() => {
    if (j && j.status !== "running") setPolling(false);
  }, [j]);

  const openTrace = (traceId: string) => {
    if (!traceId) return;
    const sp = new URLSearchParams(params.toString());
    sp.set("trace", traceId);
    router.replace(`/backtests/${id}?${sp.toString()}`, { scroll: false });
  };
  const closeTrace = () => router.replace(`/backtests/${id}`, { scroll: false });

  async function cancel() {
    try {
      await api(`/backtests/${id}/cancel`, { body: {} });
    } catch (e) {
      setCancelErr(e as ApiError);
    }
  }

  async function exportJson() {
    setExporting(true);
    try {
      const res = await fetch(apiUrl(`/backtests/${id}/export`), { headers: authHeader() });
      if (!res.ok) throw new ApiError(res.status, "export_failed", "Export failed");
      const blob = await res.blob();
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `${id}-synthetic.json`;
      a.click();
      URL.revokeObjectURL(url);
    } catch (e) {
      setCancelErr(e as ApiError);
    } finally {
      setExporting(false);
    }
  }

  if (job.error && !j) {
    return (
      <PageBody>
        <ErrorState error={job.error} retry={job.reload} />
      </PageBody>
    );
  }
  if (!j) return <LoadingBlock label="Loading backtest…" />;
  const r = j.result;

  return (
    <>
      <PageHeader
        eyebrow={
          <span className="inline-flex items-center gap-2">
            <Link href="/backtests" className="hover:text-fg">
              Backtests
            </Link>
            <span>/</span>
            <span className="font-mono normal-case tracking-normal">{id}</span>
          </span>
        }
        title={`${j.summary.strategyName} · v${j.summary.version}`}
        description={
          <span className="inline-flex flex-wrap items-center gap-2">
            <Badge variant="demo">Synthetic fixture replay</Badge>
            <span className="font-mono text-[11px]">{shortHash(j.summary.hash)}</span>
            <span>· {j.summary.costProfileId}</span>
            {j.summary.seed !== undefined && <span>· seed {j.summary.seed}</span>}
          </span>
        }
        actions={
          <>
            <Button variant="ghost" size="sm" onClick={() => router.push(`/strategies/${j.summary.strategyId}`)}>
              <ExternalLink className="size-3.5" aria-hidden /> Strategy
            </Button>
            {j.status === "running" ? (
              <Button variant="danger" size="sm" onClick={cancel}>
                <Ban className="size-3.5" aria-hidden /> Cancel
              </Button>
            ) : (
              <Button variant="secondary" size="sm" onClick={exportJson} disabled={exporting || !r} data-testid="export-json">
                <Download className="size-3.5" aria-hidden /> {exporting ? "Exporting…" : "Export JSON"}
              </Button>
            )}
          </>
        }
      />
      <PageBody>
        <SyntheticNotice>Every price, pool and trade in this run is generated by a deterministic synthetic fixture. Results are a price-based simulation, not evidence of live profitability.</SyntheticNotice>
        {cancelErr && <ErrorState error={cancelErr} retry={() => setCancelErr(null)} />}
        {j.status === "running" && (
          <Panel title="Replaying fixture…">
            <div className="space-y-2" role="status" aria-live="polite">
              <div className="h-2 overflow-hidden rounded-full bg-white/[0.06]" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(j.progress * 100)} aria-label="Backtest progress">
                <div className="h-full rounded-full bg-accent transition-[width] duration-500" style={{ width: `${Math.max(2, j.progress * 100)}%` }} />
              </div>
              <p className="text-[12.5px] text-fg-muted">{Math.round(j.progress * 100)}% of events processed. You can cancel; a cancelled run keeps its partial, clearly labelled result.</p>
            </div>
          </Panel>
        )}
        {j.status === "failed" && <ErrorState error={new Error(j.error ?? "The run failed.")} />}
        {r && (
          <>
            {r.cancelled && <p className="rounded-lg border border-warning/30 bg-warning-soft px-3 py-2 text-[13px] text-warning">Cancelled — results cover the replay only up to {utc(r.processedUntilMs)} UTC.</p>}
            <div className="flex flex-wrap items-center justify-between gap-3">
              <Segmented
                label="Result sections"
                value={tab}
                onChange={setTab}
                options={[
                  { value: "overview", label: "Overview" },
                  { value: "trades", label: `Trades (${r.trades.length})` },
                  { value: "decisions", label: "Decisions" },
                  { value: "orders", label: `Orders (${r.orders.length})` },
                  { value: "config", label: "Config & data" },
                ]}
              />
              <span className="text-[12px] text-fg-subtle">
                {int(r.counters.events)} events · {int(r.counters.evaluations)} evaluations · {r.modeLabel}
              </span>
            </div>
            {tab === "overview" && <Overview r={r} onTrace={openTrace} />}
            {tab === "trades" && <Trades r={r} onTrace={openTrace} />}
            {tab === "decisions" && <Decisions r={r} onTrace={openTrace} />}
            {tab === "orders" &&
              (r.orders.length === 0 ? (
                <EmptyState title="No orders" body="No entry signal passed the risk engine, so no simulated orders were created." icon={<FlaskConical className="size-5" aria-hidden />} />
              ) : (
                <Panel title="Simulated orders" description="Click a row to see every state transition, quote and cost." bodyClassName="p-0">
                  <Table>
                    <OrderHead />
                    <tbody>
                      {r.orders.map((o) => (
                        <OrderRow key={o.id} o={o} onTrace={(x) => openTrace(x.traceId)} />
                      ))}
                    </tbody>
                  </Table>
                </Panel>
              ))}
            {tab === "config" && <Config r={r} job={j} />}
          </>
        )}
      </PageBody>
      <TraceDrawer decisionId={trace ? `${id}:${trace}` : null} onClose={closeTrace} orders={r?.orders} />
    </>
  );
}
