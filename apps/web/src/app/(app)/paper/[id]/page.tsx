"use client";
import { use, useEffect, useMemo, useState } from "react";
import Link from "next/link";
import { AlertTriangle, ArrowLeft, CircleStop, OctagonX, Pause, Play, Radio, Undo2 } from "lucide-react";
import { api, ApiError } from "@/lib/api";
import { useApi } from "@/lib/hooks";
import { LiveNotice, LiveSourceBar } from "@/components/live/LiveBits";
import type { LiveSource } from "@/lib/types-live";
import { PageHeader, PageBody, SyntheticNotice, Panel, Stat, KV, Segmented, Table, th, td } from "@/components/app/Page";
import { LineChart } from "@/components/app/Charts";
import { Dialog } from "@/components/app/Dialog";
import { ErrorState, LoadingBlock } from "@/components/app/States";
import { Badge, Button } from "@/components/ui";
import { LatencyTable, Mono, SessionStatusBadge, Tabs } from "@/components/ops/common";
import { LedgerTable, OrdersTable, PositionsTable, TraceTimeline } from "@/components/paper/parts";
import { bps, duration, int, num, pct, shortHash, sol, solNum, toBig, utc, utcTime } from "@/lib/format";
import { cn } from "@/lib/cn";
import type { PaperSession } from "@/lib/types-ops";

const SPEEDS = [10, 30, 60, 120, 600];
type Confirm = null | "stop" | "request_closure";

export default function PaperSessionPage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params);
  const { data, error, loading, reload } = useApi<{ session: PaperSession }>(`/paper/sessions/${encodeURIComponent(id)}`, { pollMs: 1000 });
  const [busy, setBusy] = useState<string | null>(null);
  const [actionErr, setActionErr] = useState<ApiError | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [confirm, setConfirm] = useState<Confirm>(null);
  const [tab, setTab] = useState<"timeline" | "orders" | "trades" | "ledger">("timeline");
  const [filter, setFilter] = useState("all");

  useEffect(() => {
    const h = () => reload();
    window.addEventListener("studio:emergency-changed", h);
    return () => window.removeEventListener("studio:emergency-changed", h);
  }, [reload]);

  const s = data?.session;
  const equity = useMemo(() => (s?.equity ?? []).map((p) => ({ t: p.tMs, v: solNum(p.equityAtomic) })), [s?.equity]);

  async function act(action: string, extra?: Record<string, unknown>) {
    setBusy(action);
    setActionErr(null);
    try {
      const r = await api<{ message: string; session: PaperSession }>(`/paper/sessions/${id}/actions`, { body: { action, ...extra } });
      setNotice(r.message);
      await reload();
    } catch (e) {
      setActionErr(e as ApiError);
    } finally {
      setBusy(null);
      setConfirm(null);
    }
  }

  if (loading && !data) return <LoadingBlock label="Loading session…" />;
  if (!s)
    return (
      <PageBody>
        <ErrorState error={error} retry={reload} />
        <Link href="/paper" className="text-[13px] text-accent hover:underline">
          ← All sessions
        </Link>
      </PageBody>
    );

  const done = s.status === "stopped" || s.status === "completed";
  const m = s.metrics;
  const pnl = toBig(s.account.equityAtomic) - toBig(s.account.initialAtomic);
  const replayClock = s.source.replayClockMs;
  const warming = replayClock < s.warmupEndMs;
  const liveSrc = s.source.kind === "live_paper" ? (s.source as unknown as LiveSource) : null;

  return (
    <>
      <PageHeader
        eyebrow={
          <Link href="/paper" className="inline-flex items-center gap-1 hover:text-fg">
            <ArrowLeft className="size-3" aria-hidden /> Paper trading
          </Link>
        }
        title={s.name}
        description={
          <span className="inline-flex flex-wrap items-center gap-2">
            <Link href={`/strategies/${s.strategyId}`} className="hover:text-fg">
              {s.strategyName} · v{s.version}
            </Link>
            <Mono className="text-[11px]">{shortHash(s.hash)}</Mono>
            <span className="text-fg-subtle">·</span>
            <Mono className="text-[11px]">{s.id}</Mono>
          </span>
        }
        actions={
          <>
            <SessionStatusBadge status={s.status} />
            <Badge variant={liveSrc ? "accent" : "demo"} data-testid="mode-label">
              <Radio className="size-3" aria-hidden /> {s.modeLabel}
            </Badge>
          </>
        }
      />
      <PageBody>
        {liveSrc ? (
          <LiveNotice>
            This session watches <strong>real Solana trades</strong> in real time. Every order, fill and position below is <strong>simulated</strong> with virtual funds against estimated pool reserves; nothing is sent to a wallet, RPC or exchange. Paper results do not predict live results.
          </LiveNotice>
        ) : (
          <SyntheticNotice>
            This session replays a <strong>recorded synthetic fixture</strong> ({s.source.datasetId}) at {s.speed}× speed. It is a demo replay, not live paper trading: no live market data is connected, and fills are simulated against the fixture&apos;s pool state.
          </SyntheticNotice>
        )}
        {liveSrc && <LiveSourceBar source={liveSrc} warmupEndMs={s.warmupEndMs} />}

        {/* Source / clock / controls bar */}
        <div className="flex flex-col gap-4 rounded-xl border border-line bg-surface/60 p-4 lg:flex-row lg:items-center lg:justify-between">
          <div className="min-w-0 flex-1 space-y-2">
            <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-[12.5px]">
              <span className="text-fg-muted">
                Source: <span className="text-fg">{s.source.label}</span>
              </span>
              <span className="text-fg-muted" aria-live="polite">
                {liveSrc ? "Engine clock" : "Replay clock"}: <span className="tabular font-mono text-fg">{utc(replayClock)} UTC</span>
              </span>
              <span className="text-fg-muted">
                Last event: <span className="tabular font-mono">{utcTime(s.source.lastEventMs)}</span>
              </span>
              {warming && <Badge variant="warning">warm-up until {utcTime(s.warmupEndMs)} · entries blocked</Badge>}
            </div>
            <div className="flex items-center gap-3">
              <div className="h-1.5 flex-1 overflow-hidden rounded-full bg-white/[0.06]" role="progressbar" aria-label="Replay progress" aria-valuenow={Math.round(s.progress * 100)} aria-valuemin={0} aria-valuemax={100}>
                <div className={cn("h-full rounded-full", done ? "bg-fg-subtle" : "bg-accent")} style={{ width: `${s.progress * 100}%` }} />
              </div>
              <span className="tabular w-10 text-right text-[12px] text-fg-muted">{pct(s.progress, 0)}</span>
            </div>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            {!liveSrc && <Segmented label="Replay speed" value={s.speed} onChange={(v) => act("set_speed", { speed: v })} options={SPEEDS.map((x) => ({ value: x, label: `${x}×` }))} />}
            {s.status === "paused" ? (
              <Button size="sm" variant="secondary" onClick={() => act("resume")} disabled={done || !!busy || s.stop.emergency} title={s.stop.emergency ? "Release the workspace emergency stop first" : undefined}>
                <Play className="size-4" aria-hidden /> Resume
              </Button>
            ) : (
              <Button size="sm" variant="secondary" onClick={() => act("pause_entries")} disabled={done || !!busy}>
                <Pause className="size-4" aria-hidden /> Pause entries
              </Button>
            )}
            <Button size="sm" variant="secondary" onClick={() => setConfirm("request_closure")} disabled={done || !!busy || s.positions.length === 0} title={s.positions.length === 0 ? "No open positions" : undefined}>
              <Undo2 className="size-4" aria-hidden /> Request closure
            </Button>
            <Button size="sm" variant="danger" onClick={() => setConfirm("stop")} disabled={done || !!busy}>
              <CircleStop className="size-4" aria-hidden /> Stop
            </Button>
          </div>
        </div>

        {(notice || actionErr) && (
          <div aria-live="polite">
            {actionErr ? (
              <ErrorState error={actionErr} />
            ) : (
              <p className="rounded-lg border border-line bg-surface/60 px-3 py-2 text-[12.5px] text-fg-muted">
                <span className="text-fg">Done.</span> {notice}
              </p>
            )}
          </div>
        )}

        {/* Risk / stop / feed alerts */}
        {(s.stop.emergency || s.stop.entriesPaused || s.stop.strategyStopped || s.feedGaps.length > 0) && (
          <div className="space-y-2" role="status">
            {s.stop.emergency && (
              <p className="flex items-start gap-2 rounded-lg border border-negative/30 bg-negative-soft px-3 py-2 text-[12.5px] text-negative">
                <OctagonX className="mt-0.5 size-4 shrink-0" aria-hidden /> Workspace emergency stop is engaged: no new orders are created. Simulated orders already in flight may still settle.
              </p>
            )}
            {s.stop.entriesPaused && !s.stop.strategyStopped && (
              <p className="flex items-start gap-2 rounded-lg border border-warning/30 bg-warning-soft px-3 py-2 text-[12.5px] text-warning">
                <Pause className="mt-0.5 size-4 shrink-0" aria-hidden /> New entries are paused. Protective exits (stops, targets, time exits) continue.
              </p>
            )}
            {s.stop.strategyStopped && (
              <p className="flex items-start gap-2 rounded-lg border border-line-strong bg-surface px-3 py-2 text-[12.5px] text-fg-muted">
                <CircleStop className="mt-0.5 size-4 shrink-0" aria-hidden /> Strategy stopped. {s.positions.length ? `${s.positions.length} virtual position(s) remain open and are marked at the last price — not liquidated.` : "No open positions."}
              </p>
            )}
            {s.feedGaps.length > 0 && (
              <p className="flex items-start gap-2 rounded-lg border border-warning/30 bg-warning-soft px-3 py-2 text-[12.5px] text-warning">
                <AlertTriangle className="mt-0.5 size-4 shrink-0" aria-hidden /> Feed gap active on {s.feedGaps.join(", ")}: new entries on that venue are blocked until data resumes; marks there may be stale.
              </p>
            )}
          </div>
        )}

        <div className="grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-6">
          <Stat label="Equity" value={sol(s.account.equityAtomic, 3)} sub={`start ${sol(s.account.initialAtomic, 2)}`} />
          <Stat label="Net P&L" value={sol(pnl, 3, { sign: true })} sub={bps(m.netReturnBps, { sign: true })} tone={pnl > 0n ? "pos" : pnl < 0n ? "neg" : "flat"} />
          <Stat label="Cash · available" value={sol(s.account.cashAtomic, 3)} sub={`reserved ${sol(s.account.reservedAtomic, 3)}`} />
          <Stat label="Positions value" value={sol(s.account.positionsValueAtomic, 3)} sub={`${s.positions.length} open · marked at spot`} />
          <Stat label="Realized · unrealized" value={sol(m.realizedPnlAtomic, 3, { sign: true })} sub={`unrealized ${sol(m.unrealizedPnlAtomic, 3, { sign: true })}`} tone={toBig(m.realizedPnlAtomic) > 0n ? "pos" : toBig(m.realizedPnlAtomic) < 0n ? "neg" : "flat"} />
          <Stat label="Trades · win rate" value={`${m.closedTrades} · ${m.winRate === null ? "—" : pct(m.winRate, 0)}`} sub={`max DD ${bps(m.maxDrawdownBps)}`} />
        </div>

        <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_360px]">
          <div className="min-w-0 space-y-4">
            <Panel title="Virtual equity (SOL)" description={`Cash + reserved + open positions marked at pool spot price, sampled ${liveSrc ? "every 15 s" : "each replay minute"}.`} actions={<Badge variant="demo">Simulated</Badge>}>
              <LineChart
                data={equity}
                baseline={solNum(s.account.initialAtomic)}
                format={(v) => num(v, 3)}
                formatT={(t) => utcTime(t).slice(0, 5)}
                summary={`Virtual equity over the session: from ${sol(s.account.initialAtomic, 2)} to ${sol(s.account.equityAtomic, 3)}. ${liveSrc ? "Real market data, simulated fills." : "Synthetic data."}`}
                height={200}
              />
            </Panel>

            <Panel title="Open positions" bodyClassName="p-0">
              <PositionsTable positions={s.positions} nowMs={replayClock} />
            </Panel>

            <section className="min-w-0 rounded-xl border border-line bg-surface/60">
              <Tabs
                label="Session activity"
                value={tab}
                onChange={setTab}
                tabs={[
                  { value: "timeline", label: `Decision timeline (${s.traces?.length ?? 0})` },
                  { value: "orders", label: `Orders (${s.orders?.length ?? 0})` },
                  { value: "trades", label: `Closed trades (${m.closedTrades})` },
                  { value: "ledger", label: "Ledger" },
                ]}
              />
              <div className="p-4" role="tabpanel" id={`panel-${tab}`} aria-labelledby={`tab-${tab}`}>
                {tab === "timeline" && (
                  <div className="space-y-3">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <Segmented
                        label="Filter decisions"
                        value={filter}
                        onChange={setFilter}
                        options={[
                          { value: "all", label: "All" },
                          { value: "orders", label: "Entries & exits" },
                          { value: "blocked", label: "Risk blocks" },
                          { value: "skips", label: "Skips & info" },
                        ]}
                      />
                      <span className="text-[11.5px] text-fg-subtle">Latest 80 · ordinary skips are sampled; counters below are complete.</span>
                    </div>
                    <TraceTimeline traces={s.traces ?? []} filter={filter} />
                  </div>
                )}
                {tab === "orders" && (
                  <div className="-m-4">
                    <OrdersTable orders={s.orders ?? []} />
                  </div>
                )}
                {tab === "trades" &&
                  ((s.trades ?? []).length ? (
                    <div className="-m-4">
                      <Table>
                        <thead>
                          <tr>
                            <th className={th}>Token</th>
                            <th className={th}>Entry → exit (UTC)</th>
                            <th className={`${th} text-right`}>Cost</th>
                            <th className={`${th} text-right`}>Proceeds</th>
                            <th className={`${th} text-right`}>Fees</th>
                            <th className={`${th} text-right`}>P&amp;L</th>
                            <th className={th}>Exit reason</th>
                          </tr>
                        </thead>
                        <tbody>
                          {(s.trades ?? []).map((t) => (
                            <tr key={t.exitOrder}>
                              <td className={cn(td, "font-sans font-medium")}>{t.symbol}</td>
                              <td className={cn(td, "text-fg-muted")}>
                                {utcTime(t.entryMs)} → {utcTime(t.exitMs)}
                              </td>
                              <td className={cn(td, "text-right")}>{sol(t.costAtomic, 3)}</td>
                              <td className={cn(td, "text-right")}>{sol(t.proceedsAtomic, 3)}</td>
                              <td className={cn(td, "text-right text-fg-muted")}>{sol(t.feesAtomic, 4)}</td>
                              <td className={cn(td, "text-right", toBig(t.pnlAtomic) > 0n ? "text-positive" : toBig(t.pnlAtomic) < 0n ? "text-negative" : "")}>
                                {sol(t.pnlAtomic, 3, { sign: true })} <span className="text-[11px] opacity-75">({bps(t.returnBps, { sign: true })})</span>
                              </td>
                              <td className={cn(td, "text-fg-muted")}>{t.exitReason.replace(/_/g, " ")}</td>
                            </tr>
                          ))}
                        </tbody>
                      </Table>
                    </div>
                  ) : (
                    <p className="py-6 text-center text-[12.5px] text-fg-subtle">No closed trades yet.</p>
                  ))}
                {tab === "ledger" && s.ledger && (
                  <div className="space-y-3">
                    <LedgerTable balances={s.ledger.balances} />
                    <p className="font-mono text-[11px] text-fg-subtle">
                      ledger head <span className="text-fg-muted">{s.ledger.headHash}</span>
                    </p>
                  </div>
                )}
              </div>
            </section>
          </div>

          <div className="space-y-4">
            <Panel title="Risk & stop status">
              <KV
                items={[
                  ["Entries", s.stop.entriesPaused || s.stop.strategyStopped || s.stop.emergency ? <Badge key="e" variant="warning">blocked</Badge> : <Badge key="e" variant="positive">allowed</Badge>],
                  ["Emergency stop", s.stop.emergency ? <Badge key="x" variant="negative">engaged</Badge> : "off"],
                  ["Risk blocks", int(s.counters.riskBlocks)],
                  ["Feed gaps seen", int(s.counters.feedGaps)],
                ]}
              />
            </Panel>
            <Panel title="Execution quality" description="Simulated lifecycle — not chain observations.">
              <KV
                items={[
                  ["Intents · fills", `${int(s.counters.intents)} · ${int(s.counters.fills)}`],
                  ["Failed · expired", `${int(s.counters.failed)} · ${int(s.counters.expired)}`],
                  ["Fill rate", m.fillRate === null ? "—" : pct(m.fillRate, 1)],
                  ["Avg fill delay", duration(m.avgFillDelayMs)],
                  ["Venue fees", sol(m.venueFeesAtomic, 4)],
                  ["Network fees", sol(m.networkFeesAtomic, 5)],
                ]}
              />
            </Panel>
            <Panel title="Engine counters">
              <KV
                items={[
                  ["Events processed", int(s.counters.events)],
                  ["Evaluations", int(s.counters.evaluations)],
                  ["Entry signals", int(s.counters.entrySignals)],
                  ["Skipped: rule false", int(s.counters.skipFalse)],
                  ["Skipped: Unknown", int(s.counters.skipUnknown)],
                  ["Skipped: warm-up", int(s.counters.skipWarmup)],
                ]}
              />
            </Panel>
            {s.latency && s.latency.length > 0 && (
              <Panel title="In-process latency" description="Wall-clock stage timings in this API process (debug or release build as started). Not on-chain execution latency." bodyClassName="p-0">
                <LatencyTable rows={s.latency} caption="Engine stage latency" compact />
              </Panel>
            )}
            {s.log && s.log.length > 0 && (
              <Panel title="Session log">
                <ul className="space-y-1.5 text-[12px]">
                  {s.log.map((l, i) => (
                    <li key={i} className="flex gap-2">
                      <span className="tabular shrink-0 font-mono text-[11px] text-fg-subtle">{utcTime(l.replayMs)}</span>
                      <span className="text-fg-muted">{l.message}</span>
                    </li>
                  ))}
                </ul>
              </Panel>
            )}
          </div>
        </div>
      </PageBody>

      <Dialog open={confirm === "stop"} onClose={() => setConfirm(null)} title="Stop this demo session?">
        <div className="space-y-2 text-[13px] text-fg-muted">
          <p>The strategy stops evaluating and creates no new orders. The session cannot be resumed — start a new session to continue.</p>
          <p>
            <strong className="text-fg">Open positions are not liquidated.</strong> {s.positions.length ? `${s.positions.length} virtual position(s) will remain open and be marked at the last observed price.` : "There are no open positions."} A stopped engine is not the same as a flat portfolio — use “Request closure” first if you want to exit.
          </p>
        </div>
        <div className="mt-5 flex justify-end gap-2">
          <Button variant="ghost" size="sm" onClick={() => setConfirm(null)}>
            Cancel
          </Button>
          <Button variant="danger" size="sm" onClick={() => act("stop")} disabled={!!busy} data-testid="confirm-stop">
            <CircleStop className="size-4" aria-hidden /> Stop strategy
          </Button>
        </div>
      </Dialog>

      <Dialog open={confirm === "request_closure"} onClose={() => setConfirm(null)} title="Request simulated closure?">
        <div className="space-y-2 text-[13px] text-fg-muted">
          <p>
            The engine will try to sell {s.positions.length} open virtual position(s) at the next simulated quote, after the configured execution delay. Fees, price impact and slippage apply.
          </p>
          <p>Closure is simulated and may fail or expire, for example in illiquid pools or during a feed gap. Failed attempts are reported, not retried without bound.</p>
        </div>
        <div className="mt-5 flex justify-end gap-2">
          <Button variant="ghost" size="sm" onClick={() => setConfirm(null)}>
            Cancel
          </Button>
          <Button size="sm" onClick={() => act("request_closure")} disabled={!!busy}>
            <Undo2 className="size-4" aria-hidden /> Request closure
          </Button>
        </div>
      </Dialog>
    </>
  );
}
