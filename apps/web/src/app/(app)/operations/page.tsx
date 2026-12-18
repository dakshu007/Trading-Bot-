"use client";
import { AlertOctagon, AlertTriangle, Gauge } from "lucide-react";
import { useApi } from "@/lib/hooks";
import { PageHeader, PageBody, SyntheticNotice, Panel, Stat, KV, Table, th, td } from "@/components/app/Page";
import { ErrorState, LoadingBlock, EmptyState } from "@/components/app/States";
import { Badge, Kbd, StatusDot } from "@/components/ui";
import { LatencyTable, Mono } from "@/components/ops/common";
import { duration, int, ns, shortHash, utc, utcTime } from "@/lib/format";
import { cn } from "@/lib/cn";
import type { AuditEvent, LatencySummary, OperationsResponse } from "@/lib/types-ops";
import Link from "next/link";

function asLatencyRows(v: unknown): LatencySummary[] | null {
  if (!Array.isArray(v) || !v.length) return null;
  const ok = v.every((r) => r && typeof r === "object" && "stage" in r && "p50Ns" in r);
  return ok ? (v as LatencySummary[]) : null;
}

function BenchPanel({ bench }: { bench: unknown }) {
  if (!bench || typeof bench !== "object") {
    return (
      <Panel title="Release benchmarks" description="Measured with the benchmark CLI on an optimized build.">
        <div className="flex items-start gap-3 text-[13px] text-fg-muted">
          <Gauge className="mt-0.5 size-4 shrink-0 text-fg-subtle" aria-hidden />
          <p>
            No benchmark results recorded yet. Run <Kbd>pnpm bench</Kbd> to measure the release build; results are written to <Mono>docs/bench/latest.json</Mono> and shown here with hardware and load details. Nothing is estimated.
          </p>
        </div>
      </Panel>
    );
  }
  const b = bench as Record<string, unknown>;
  const obj = (v: unknown) => (v && typeof v === "object" && !Array.isArray(v) ? (v as Record<string, unknown>) : null);
  const arr = (v: unknown) => (Array.isArray(v) ? (v.filter((x) => obj(x)) as Record<string, unknown>[]) : []);
  const n = (v: unknown) => (typeof v === "number" && Number.isFinite(v) ? v : null);
  const s = (v: unknown) => (typeof v === "string" ? v : null);
  const env = obj(b.environment);
  const envRows = env ? Object.entries(env).filter(([, v]) => ["string", "number", "boolean"].includes(typeof v)) : [];
  const micro = (["ruleEval", "journal"] as const)
    .map((k) => obj(b[k]))
    .filter((x): x is Record<string, unknown> => !!x && n(x.p50Ns) !== null)
    .map((x) => ({ stage: s(x.name) ?? "benchmark", samples: n(x.samples) ?? 0, p50Ns: n(x.p50Ns) ?? 0, p95Ns: n(x.p95Ns) ?? 0, p99Ns: n(x.p99Ns) ?? 0, p999Ns: n(x.p999Ns), maxNs: n(x.maxNs) ?? 0, note: s(x.note) }));
  const ft = obj(b.featureThroughput);
  const openLoop = arr(b.openLoop);
  const replay = arr(b.replay);
  const firstStages = replay[0] ? asLatencyRows(replay[0].stageLatency) : null;
  const generic = asLatencyRows(b.stages) ?? asLatencyRows(b.latency) ?? asLatencyRows(b.stageLatency);
  const known = micro.length > 0 || openLoop.length > 0 || replay.length > 0 || !!ft;
  const fmtRate = (v: number | null) => (v === null ? "—" : `${int(Math.round(v))} ev/s`);
  const generated = n(b.generatedAtUnixMs);
  return (
    <Panel
      title="Release benchmarks"
      description="From docs/bench/latest.json — in-process engine measurements on synthetic fixtures, not on-chain execution latency and not a competitive claim."
      actions={generated !== null ? <span className="font-mono text-[11.5px] text-fg-subtle">{utc(generated)} UTC</span> : undefined}
      bodyClassName="space-y-5"
    >
      {s(b.label) && <p className="rounded-lg border border-warning/25 bg-warning-soft px-3 py-2 text-[12.5px] text-warning">{s(b.label)}</p>}
      {envRows.length > 0 && (
        <div>
          <h3 className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-fg-subtle">Environment</h3>
          <KV items={envRows.map(([k, v]) => [k, typeof v === "number" ? v.toLocaleString("en-US", { maximumFractionDigits: 2 }) : String(v)])} />
        </div>
      )}
      {micro.length > 0 && (
        <div>
          <h3 className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-fg-subtle">Micro-benchmarks</h3>
          <div className="-mx-4 overflow-x-auto">
            <LatencyTable rows={micro} caption="Micro-benchmark latency" />
          </div>
          <ul className="mt-2 space-y-1 text-[11.5px] text-fg-subtle">
            {micro.filter((m) => m.note).map((m) => (
              <li key={m.stage}>
                <span className="text-fg-muted">{m.stage}:</span> {m.note}
              </li>
            ))}
          </ul>
        </div>
      )}
      {ft && (
        <div className="grid gap-3 sm:grid-cols-3">
          <Stat label="Feature update throughput" value={fmtRate(n(ft.eventsPerSec))} sub={`${int(n(ft.events))} events · ${int(n(ft.features))} features · single thread`} />
          {replay[0] && <Stat label="Replay throughput" value={fmtRate(n(replay[0].eventsPerSec))} sub={`${s(replay[0].strategy) ?? "strategy"} · ${int(n(replay[0].events))} events`} />}
          {n(b.totalWallMs) !== null && <Stat label="Bench wall time" value={duration(n(b.totalWallMs))} sub={b.quick ? "quick mode" : "full run"} />}
        </div>
      )}
      {openLoop.length > 0 && (
        <div>
          <h3 className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-fg-subtle">Open-loop load (event → decision + risk)</h3>
          <div className="-mx-4 overflow-x-auto">
            <Table>
              <caption className="sr-only">Open-loop load test results</caption>
              <thead>
                <tr>
                  <th className={th}>Strategies</th>
                  <th className={cn(th, "text-right")}>Target</th>
                  <th className={cn(th, "text-right")}>Achieved</th>
                  <th className={cn(th, "text-right")}>p50</th>
                  <th className={cn(th, "text-right")}>p99</th>
                  <th className={cn(th, "text-right")}>p99.9</th>
                  <th className={th}>Result</th>
                </tr>
              </thead>
              <tbody>
                {openLoop.map((r, i) => (
                  <tr key={i}>
                    <td className={td}>{int(n(r.strategies))}</td>
                    <td className={cn(td, "text-right text-fg-muted")}>{fmtRate(n(r.targetRate))}</td>
                    <td className={cn(td, "text-right")}>{fmtRate(n(r.achievedRate))}</td>
                    <td className={cn(td, "text-right")}>{ns(n(r.p50Ns))}</td>
                    <td className={cn(td, "text-right")}>{ns(n(r.p99Ns))}</td>
                    <td className={cn(td, "text-right text-fg-muted")}>{n(r.p999Ns) === null ? "n/a" : ns(n(r.p999Ns))}</td>
                    <td className={td}>{r.saturated ? <Badge variant="warning">Saturated</Badge> : <Badge variant="positive">Sustained</Badge>}</td>
                  </tr>
                ))}
              </tbody>
            </Table>
          </div>
          {s(openLoop[0]?.fanOut) && <p className="mt-2 text-[11.5px] text-fg-subtle">Fan-out: {s(openLoop[0]?.fanOut)}. Saturated runs could not keep up with the target rate; their latencies include queueing backlog.</p>}
        </div>
      )}
      {replay.length > 0 && (
        <div>
          <h3 className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-fg-subtle">Fixture replay</h3>
          <div className="-mx-4 overflow-x-auto">
            <Table>
              <caption className="sr-only">Replay benchmark per strategy</caption>
              <thead>
                <tr>
                  <th className={th}>Strategy</th>
                  <th className={cn(th, "text-right")}>Events</th>
                  <th className={cn(th, "text-right")}>Throughput</th>
                  <th className={cn(th, "text-right")}>Intents</th>
                  <th className={cn(th, "text-right")}>Trades</th>
                  <th className={th}>Decisions hash</th>
                </tr>
              </thead>
              <tbody>
                {replay.map((r, i) => (
                  <tr key={i}>
                    <td className={cn(td, "font-mono text-[12px]")}>{s(r.strategy) ?? "—"}</td>
                    <td className={cn(td, "text-right text-fg-muted")}>{int(n(r.events))}</td>
                    <td className={cn(td, "text-right")}>{fmtRate(n(r.eventsPerSec))}</td>
                    <td className={cn(td, "text-right")}>{int(n(r.intents))}</td>
                    <td className={cn(td, "text-right")}>{int(n(r.trades))}</td>
                    <td className={cn(td, "font-mono text-[11.5px] text-fg-muted")} title={s(r.decisionsHash) ?? undefined}>{shortHash(s(r.decisionsHash))}</td>
                  </tr>
                ))}
              </tbody>
            </Table>
          </div>
        </div>
      )}
      {firstStages && (
        <div>
          <h3 className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-fg-subtle">Stage latency · {s(replay[0]?.strategy)}</h3>
          <div className="-mx-4 overflow-x-auto">
            <LatencyTable rows={firstStages} caption="Replay stage latency" />
          </div>
        </div>
      )}
      {!known && generic && (
        <div className="-mx-4">
          <LatencyTable rows={generic} caption="Benchmark stage latency" />
        </div>
      )}
      {!known && !generic && <pre className="max-h-72 overflow-auto rounded-lg bg-bg/60 p-3 font-mono text-[11px] text-fg-muted">{JSON.stringify(bench, null, 2)}</pre>}
    </Panel>
  );
}

export default function OperationsPage() {
  const { data, error, loading, reload } = useApi<OperationsResponse>("/operations", { pollMs: 2000 });
  const audit = useApi<{ events: AuditEvent[] }>("/audit", { pollMs: 5000 });

  if (loading && !data) return <LoadingBlock label="Loading operations…" />;

  return (
    <>
      <PageHeader
        eyebrow="Operations"
        title="Health & telemetry"
        description="Feed freshness, engine activity, risk blocks, job queues and stage latency for this workspace. The emergency stop in the header stays reachable even if this page fails."
        actions={data && (data.emergencyStop ? <Badge variant="negative">Emergency stop engaged</Badge> : <Badge variant="positive">No stop engaged</Badge>)}
      />
      <PageBody>
        <ErrorState error={error} retry={reload} />
        {data && (
          <>
            {data.alerts.length > 0 && (
              <ul className="space-y-2" aria-label="Active alerts">
                {data.alerts.map((a, i) => (
                  <li key={i} className={cn("flex items-start gap-2 rounded-lg border px-3 py-2 text-[13px]", a.level === "critical" ? "border-negative/30 bg-negative-soft text-negative" : "border-warning/30 bg-warning-soft text-warning")}>
                    {a.level === "critical" ? <AlertOctagon className="mt-0.5 size-4 shrink-0" aria-hidden /> : <AlertTriangle className="mt-0.5 size-4 shrink-0" aria-hidden />}
                    <span>
                      <span className="font-semibold uppercase">{a.level}</span> · {a.message}
                    </span>
                  </li>
                ))}
              </ul>
            )}

            <div className="grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-6">
              <Stat label="Uptime" value={duration(data.uptimeMs)} sub={data.engineVersion} />
              <Stat label="Events processed" value={int(data.eventsProcessed)} sub="across demo sessions" />
              <Stat label="Risk blocks" value={int(data.riskBlocks)} sub="denied intents" tone={data.riskBlocks > 0 ? "warn" : "flat"} />
              <Stat label="Jobs" value={`${data.jobs.running} running`} sub={`${data.jobs.completed} completed`} />
              <Stat label="API requests" value={int(data.apiRequests)} sub={`${int(data.assistantRequests)} assistant`} />
              <Stat label="Emergency stop" value={data.emergencyStop ? "Engaged" : "Off"} tone={data.emergencyStop ? "neg" : "flat"} />
            </div>

            <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_380px]">
              <Panel title="Component health" bodyClassName="p-0">
                <ul className="divide-y divide-line">
                  {data.health.map((h) => (
                    <li key={h.component} className="flex items-center justify-between gap-4 px-4 py-3">
                      <div className="min-w-0">
                        <div className="text-[13px] font-medium">{h.component}</div>
                        <div className="text-[12px] text-fg-muted">{h.detail}</div>
                      </div>
                      <StatusDot status={h.status === "ok" ? "ok" : h.status === "warn" ? "warn" : h.status === "error" ? "error" : "idle"} label={h.status === "ok" ? "Healthy" : h.status === "warn" ? "Degraded" : h.status} />
                    </li>
                  ))}
                </ul>
              </Panel>
              <Panel title="Dataset">
                <SyntheticNotice className="mb-3">Synthetic fixture dataset.</SyntheticNotice>
                <KV
                  items={[
                    ["ID", <Mono key="i">{data.dataset.id}</Mono>],
                    ["Hash", <Mono key="h" title={data.dataset.hash}>{shortHash(data.dataset.hash)}</Mono>],
                    ["Events", int(data.dataset.events)],
                    ["Missing intervals", data.dataset.missingIntervals.length],
                  ]}
                />
                {data.dataset.missingIntervals.map((g) => (
                  <p key={g.startMs} className="mt-2 rounded-lg border border-warning/25 bg-warning-soft p-2 text-[12px] text-warning">
                    {g.venue}: {utcTime(g.startMs)} → {utcTime(g.endMs)} UTC ({duration(g.endMs - g.startMs)}) — {g.reason}
                  </p>
                ))}
              </Panel>
            </div>

            <div className="grid gap-4 xl:grid-cols-2">
              <Panel title="Demo session ingestion" description="Lag = recorded events the replay has not reached yet (it is paced, not backlogged)." bodyClassName="p-0">
                {data.paperSessions.length ? (
                  <Table>
                    <thead>
                      <tr>
                        <th className={th}>Session</th>
                        <th className={th}>Status</th>
                        <th className={`${th} text-right`}>Events</th>
                        <th className={`${th} text-right`}>Remaining</th>
                        <th className={th}>Replay clock (UTC)</th>
                      </tr>
                    </thead>
                    <tbody>
                      {data.paperSessions.map((p) => (
                        <tr key={p.id}>
                          <td className={td}>
                            <Link href={`/paper/${p.id}`} className="font-mono text-[12px] text-accent hover:underline">
                              {p.id}
                            </Link>
                          </td>
                          <td className={td}>
                            <Badge>{p.status}</Badge>
                          </td>
                          <td className={cn(td, "text-right")}>{int(p.events)}</td>
                          <td className={cn(td, "text-right text-fg-muted")}>{int(p.lagEvents)}</td>
                          <td className={cn(td, "font-mono text-[12px] text-fg-muted")}>{utcTime(p.replayClockMs)}</td>
                        </tr>
                      ))}
                    </tbody>
                  </Table>
                ) : (
                  <div className="p-4">
                    <EmptyState title="No demo sessions" body="Ingestion stats appear once a demo replay session runs." />
                  </div>
                )}
              </Panel>
              <Panel title="Session stage latency" description="Most recent demo session, in-process wall clock. p99.9 needs ≥ 1,000 samples." bodyClassName="p-0">
                {data.sessionLatency && data.sessionLatency.length ? (
                  <div className="overflow-x-auto"><LatencyTable rows={data.sessionLatency} caption="Session stage latency" /></div>
                ) : (
                  <div className="p-4">
                    <EmptyState title="No samples yet" body="Latency is recorded while a session processes events." />
                  </div>
                )}
              </Panel>
            </div>

            <BenchPanel bench={data.bench} />
          </>
        )}

        <Panel title="Audit log" description="Consequential actions in this workspace, newest first. Secrets are never recorded." bodyClassName="p-0">
          <ErrorState error={audit.error} className="m-4" />
          {audit.data && audit.data.events.length === 0 && <p className="p-4 text-[12.5px] text-fg-subtle">No audit events yet.</p>}
          {audit.data && audit.data.events.length > 0 && (
            <div className="max-h-[420px] overflow-auto">
              <Table>
                <thead className="sticky top-0 bg-surface">
                  <tr>
                    <th className={th}>Time (UTC)</th>
                    <th className={th}>Action</th>
                    <th className={th}>Target</th>
                    <th className={th}>Detail</th>
                  </tr>
                </thead>
                <tbody>
                  {audit.data.events.map((e) => (
                    <tr key={e.id}>
                      <td className={cn(td, "font-mono text-[11.5px] text-fg-muted")}>{utc(e.tMs)}</td>
                      <td className={td}>
                        <Badge variant={e.action.includes("emergency") || e.action.includes("refused") ? "warning" : "neutral"} className="font-mono">
                          {e.action}
                        </Badge>
                      </td>
                      <td className={cn(td, "font-mono text-[12px]")}>{e.target}</td>
                      <td className={cn(td, "max-w-[420px] truncate whitespace-nowrap font-sans text-fg-muted")} title={e.detail}>
                        {e.detail || "—"}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </Table>
            </div>
          )}
        </Panel>
      </PageBody>
    </>
  );
}
