"use client";
import { useCallback, useState } from "react";
import Link from "next/link";
import { Ban, CheckCircle2, CircleDashed, CircleMinus, CircleStop, Lock, MinusCircle, Rocket, ShieldAlert, TriangleAlert, XCircle } from "lucide-react";
import { api, ApiError } from "@/lib/api";
import { useApi } from "@/lib/hooks";
import { DevnetRehearsalPanel } from "@/components/live/LiveBits";
import { PageHeader, PageBody, SyntheticNotice, Panel, Field, inputClass } from "@/components/app/Page";
import { Dialog } from "@/components/app/Dialog";
import { ErrorState, EmptyState, Skeleton } from "@/components/app/States";
import { Badge, Button } from "@/components/ui";
import { KVWide, Mono, StrategyVersionPicker } from "@/components/ops/common";
import { bps, duration, shortHash, sol, utc } from "@/lib/format";
import { cn } from "@/lib/cn";
import type { Check, Deployment } from "@/lib/types-ops";

const checkStyle: Record<string, { icon: React.ReactNode; cls: string; label: string }> = {
  pass: { icon: <CheckCircle2 className="size-4" aria-hidden />, cls: "text-positive", label: "Pass" },
  warn: { icon: <TriangleAlert className="size-4" aria-hidden />, cls: "text-warning", label: "Warning" },
  fail: { icon: <XCircle className="size-4" aria-hidden />, cls: "text-negative", label: "Fail" },
  simulated: { icon: <CircleDashed className="size-4" aria-hidden />, cls: "text-accent", label: "Simulated" },
  unavailable: { icon: <Ban className="size-4" aria-hidden />, cls: "text-fg-subtle", label: "Unavailable" },
  not_started: { icon: <MinusCircle className="size-4" aria-hidden />, cls: "text-fg-subtle", label: "Not started" },
};

function CheckList({ checks }: { checks: Check[] }) {
  return (
    <ul className="divide-y divide-line">
      {checks.map((c) => {
        const st = checkStyle[c.status] ?? { icon: <CircleMinus className="size-4" aria-hidden />, cls: "text-fg-muted", label: c.status };
        return (
          <li key={c.name} className="flex items-start gap-3 py-2.5">
            <span className={cn("mt-0.5", st.cls)}>{st.icon}</span>
            <div className="min-w-0 flex-1">
              <div className="text-[13px] text-fg">{c.name}</div>
              <div className={cn("text-[12px] text-fg-muted", c.detail.startsWith("sha256:") && "break-all font-mono text-[11px]")}>{c.detail}</div>
            </div>
            <span className={cn("shrink-0 text-[11px] font-medium uppercase tracking-wider", st.cls)}>{st.label}</span>
          </li>
        );
      })}
    </ul>
  );
}

function RehearsalReview({ d, onStop, onActivate, stopping }: { d: Deployment; onStop: () => void; onActivate: () => void; stopping: boolean }) {
  const r = d.rehearsal;
  const expires = d.createdMs + r.expiresInHours * 3_600_000;
  const sizing = r.sizing.kind === "fixed_quote" ? `${sol(r.sizing.amountAtomic, 3)} per entry` : `${bps(r.sizing.bps ?? 0)} of budget, max ${sol(r.sizing.maxAtomic, 3)}`;
  return (
    <div className="space-y-4">
      <div className="rounded-xl border border-accent/25 bg-accent-soft/30 p-4">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="min-w-0">
            <div className="text-[11px] font-medium uppercase tracking-[0.12em] text-accent">Deployment rehearsal · {d.id}</div>
            <div className="mt-1 text-lg font-semibold">
              {r.strategyName} <span className="text-fg-muted">v{d.version}</span>
            </div>
            <div className="mt-1 break-all font-mono text-[11px] text-fg-muted">revision {d.hash}</div>
          </div>
          <Badge variant={d.status === "stopped" ? "neutral" : "accent"}>{d.status}</Badge>
        </div>
        <p className="mt-3 text-[13px] text-fg">{r.outcome}</p>
      </div>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <Panel title="Authorization scope (simulated)">
          <KVWide
            items={[
              ["Account", <span key="a" className="text-right">{r.account}</span>],
              ["Capital budget", sol(r.budgetAtomic, 3)],
              ["Allowed venues", <span key="v" className="font-mono text-[11.5px]">{r.allowedVenues.join(", ")}</span>],
              ["Sizing", sizing],
              ["Max order", sol(r.limits.maxOrderQuoteAtomic, 3)],
              ["Max open positions", r.limits.maxOpenPositions],
              ["Max slippage", `${bps(r.limits.maxSlippageBps)} (${r.limits.maxSlippageBps} bps)`],
              ["Max data age", duration(r.limits.maxDataAgeMs)],
              ["Cooldown", duration(r.limits.cooldownMs)],
              ["Cost profile", <Mono key="c">{r.costProfile}</Mono>],
              ["Expires", `${utc(expires, { seconds: false })} UTC (${r.expiresInHours} h)`],
            ]}
          />
        </Panel>
        <Panel title="Account risk policy (most restrictive wins)">
          <KVWide
            items={[
              ["Max order", sol(String(r.riskPolicy.maxOrderAtomic), 3)],
              ["Max total exposure", sol(String(r.riskPolicy.maxTotalExposureAtomic), 3)],
              ["Max per-instrument exposure", sol(String(r.riskPolicy.maxInstrumentExposureAtomic), 3)],
              ["Daily loss limit", sol(String(r.riskPolicy.dailyLossLimitAtomic), 3)],
              ["Max drawdown", bps(Number(r.riskPolicy.maxDrawdownBps))],
              ["Fee reserve", sol(String(r.riskPolicy.feeReserveAtomic), 3)],
              ["Orders per minute", String(r.riskPolicy.maxOrdersPerMinute)],
            ]}
          />
          <p className="mt-3 text-[11.5px] text-fg-subtle">Limits cap what the engine will submit. They cannot cap every possible loss under smart-contract, wallet or system failure.</p>
        </Panel>
      </div>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <Panel title="Rules being authorized">
          <ul className="space-y-1.5 text-[12.5px]">
            {r.rules.map((x) => (
              <li key={x.id} className="flex gap-2">
                <Mono className="w-14 shrink-0 text-[11px]">{x.id}</Mono>
                <span className="text-fg-muted">{x.description}</span>
              </li>
            ))}
          </ul>
          <ul className="mt-3 list-disc space-y-1 border-t border-line pl-4 pt-3 text-[12px] text-fg-muted">
            {r.policyLines.map((l, i) => (
              <li key={i}>{l}</li>
            ))}
          </ul>
        </Panel>
        <Panel title="Readiness gates">
          <CheckList checks={r.checks} />
        </Panel>
      </div>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <Panel title="Simulator limitations">
          <ul className="list-disc space-y-1 pl-4 text-[12.5px] text-fg-muted">
            {r.simulatorLimitations.map((l) => (
              <li key={l}>{l}</li>
            ))}
          </ul>
        </Panel>
        <Panel title="Stop options available">
          <ul className="list-disc space-y-1 pl-4 text-[12.5px] text-fg-muted">
            {r.stopOptions.map((l) => (
              <li key={l}>{l}</li>
            ))}
          </ul>
        </Panel>
      </div>

      <Panel title="Devnet signing rehearsal (test network)">
        <DevnetRehearsalPanel deploymentId={d.id} deploymentStatus={d.status} />
      </Panel>

      <div className="flex flex-col gap-3 rounded-xl border border-line bg-surface/60 p-4">
        <div className="flex items-start gap-3 text-[12.5px] text-fg-muted">
          <Lock className="mt-0.5 size-4 shrink-0 text-fg-subtle" aria-hidden />
          <p>
            <strong className="text-fg">Go live is disabled.</strong> This build has no live execution adapter, no real signer and no wallet authorization path, and independent security, legal and operational review has not happened. Losses are possible in real trading even with every limit set.
          </p>
        </div>
        <div className="flex flex-wrap justify-end gap-2">
          <Button size="sm" variant="secondary" disabled aria-describedby="golive-why" title="Live trading is disabled in this build">
            <Rocket className="size-4" aria-hidden /> Go live
          </Button>
          <span id="golive-why" className="sr-only">
            Live trading is disabled in this build.
          </span>
          <Button size="sm" variant="ghost" onClick={onActivate} data-testid="try-activate">
            <ShieldAlert className="size-4" aria-hidden /> Try activation (will be refused)
          </Button>
          {d.status !== "stopped" && (
            <Button size="sm" variant="danger" onClick={onStop} disabled={stopping}>
              <CircleStop className="size-4" aria-hidden /> Stop rehearsal
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}

export default function DeploymentsPage() {
  const { data, error, loading, reload } = useApi<{ deployments: Deployment[]; liveTradingEnabled: boolean }>("/deployments");
  const [strategyId, setStrategyId] = useState("");
  const [version, setVersion] = useState<number | null>(null);
  const [budget, setBudget] = useState("2");
  const [expiry, setExpiry] = useState(24);
  const [ack, setAck] = useState(false);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<ApiError | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [refusal, setRefusal] = useState<ApiError | null>(null);
  const [stopping, setStopping] = useState(false);
  const [stopFor, setStopFor] = useState<Deployment | null>(null);

  const onPick = useCallback((s: string, v: number | null) => {
    setStrategyId(s);
    setVersion(v);
  }, []);

  const deps = data?.deployments ?? [];
  const current = deps.find((d) => d.id === selected) ?? deps[0];

  async function rehearse(e: React.FormEvent) {
    e.preventDefault();
    setBusy(true);
    setErr(null);
    try {
      const r = await api<{ deployment: Deployment }>("/deployments/rehearse", { body: { strategyId, version, budgetSol: budget, expiresInHours: expiry, acknowledgeLosses: ack } });
      await reload();
      setSelected(r.deployment.id);
      setAck(false);
    } catch (e) {
      setErr(e as ApiError);
    } finally {
      setBusy(false);
    }
  }

  async function activate(d: Deployment) {
    try {
      await api(`/deployments/${d.id}/activate`, { body: {} });
      setRefusal(new ApiError(200, "unexpected", "Activation unexpectedly succeeded — report this as a release blocker."));
    } catch (e) {
      setRefusal(e as ApiError);
    }
  }

  async function stop(d: Deployment) {
    setStopping(true);
    try {
      await api(`/deployments/${d.id}/stop`, { body: {} });
      await reload();
    } catch (e) {
      setErr(e as ApiError);
    } finally {
      setStopping(false);
      setStopFor(null);
    }
  }

  return (
    <>
      <PageHeader
        eyebrow="Deployment Center"
        title="Rehearse a deployment"
        description="Walk through the exact authorization a live deployment would need — revision, budget, limits, expiry and stop options — without connecting a wallet or touching funds."
        actions={
          <Badge variant="negative">
            <Lock className="size-3" aria-hidden /> Live trading disabled
          </Badge>
        }
      />
      <PageBody>
        <SyntheticNotice>Rehearsals use a mock read-only wallet and a mock signer that refuses live mode unconditionally. No transaction is created, signed or broadcast.</SyntheticNotice>
        <div className="grid grid-cols-1 gap-6 xl:grid-cols-[400px_minmax(0,1fr)]">
          <div className="space-y-4">
            <Panel title="New rehearsal">
              <form onSubmit={rehearse} className="space-y-4">
                <StrategyVersionPicker strategyId={strategyId} version={version} onChange={onPick} idPrefix="dep" />
                <div className="grid gap-3 sm:grid-cols-2">
                  <Field label="Capital budget (SOL)" htmlFor="dep-budget">
                    <input id="dep-budget" className={inputClass} inputMode="decimal" value={budget} onChange={(e) => setBudget(e.target.value)} required />
                  </Field>
                  <Field label="Expires after (hours)" htmlFor="dep-exp">
                    <input id="dep-exp" type="number" min={1} max={720} className={inputClass} value={expiry} onChange={(e) => setExpiry(Number(e.target.value))} />
                  </Field>
                </div>
                <label className="flex items-start gap-2.5 rounded-lg border border-line-strong p-3 text-[12.5px] text-fg-muted">
                  <input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} className="mt-0.5 size-4 accent-[var(--color-accent)]" required data-testid="ack-losses" />
                  <span>I understand that automated trading can lose money, that stops are triggers and not guaranteed prices, and that simulated results do not predict live results.</span>
                </label>
                <ErrorState error={err} />
                <Button type="submit" className="w-full" disabled={busy || !ack || version === null} data-testid="rehearse">
                  <Rocket className="size-4" aria-hidden /> {busy ? "Rehearsing…" : "Rehearse deployment"}
                </Button>
              </form>
            </Panel>

            <section aria-labelledby="dep-list-h" className="space-y-2">
              <h2 id="dep-list-h" className="text-[13px] font-semibold">
                Rehearsals
              </h2>
              <ErrorState error={error} retry={reload} />
              {loading && !data ? (
                <Skeleton className="h-16 w-full" />
              ) : deps.length === 0 ? (
                <EmptyState title="No rehearsals yet" body="Rehearse a version to review its authorization scope." />
              ) : (
                <ul className="space-y-1.5">
                  {deps.map((d) => (
                    <li key={d.id}>
                      <button type="button"
                        onClick={() => setSelected(d.id)}
                        aria-current={current?.id === d.id}
                        className={cn("w-full rounded-lg border px-3 py-2.5 text-left transition-colors focus-visible:outline-2 focus-visible:outline-accent", current?.id === d.id ? "border-accent/40 bg-accent-soft/30" : "border-line hover:border-line-strong")}
                      >
                        <div className="flex items-center justify-between gap-2">
                          <span className="truncate text-[13px] font-medium">
                            {d.rehearsal.strategyName} <span className="text-fg-muted">v{d.version}</span>
                          </span>
                          <Badge variant={d.status === "stopped" ? "neutral" : "accent"}>{d.status}</Badge>
                        </div>
                        <div className="mt-0.5 font-mono text-[11px] text-fg-subtle">
                          {d.id} · {sol(d.rehearsal.budgetAtomic, 2)} · {shortHash(d.hash)}
                        </div>
                      </button>
                    </li>
                  ))}
                </ul>
              )}
            </section>
          </div>

          <div className="min-w-0">
            {current ? (
              <RehearsalReview d={current} onStop={() => setStopFor(current)} onActivate={() => activate(current)} stopping={stopping} />
            ) : (
              <EmptyState
                icon={<Rocket className="size-5" aria-hidden />}
                title="Nothing to review yet"
                body={
                  <>
                    A rehearsal shows the exact revision, account, limits and readiness gates. Backtest and paper-trade the version first — see{" "}
                    <Link href="/backtests" className="text-accent hover:underline">
                      Backtests
                    </Link>{" "}
                    and{" "}
                    <Link href="/paper" className="text-accent hover:underline">
                      Paper trading
                    </Link>
                    .
                  </>
                }
              />
            )}
          </div>
        </div>
      </PageBody>

      <Dialog open={!!refusal} onClose={() => setRefusal(null)} title="Activation refused by the server">
        {refusal && (
          <div className="space-y-3 text-[13px]" data-testid="activation-refusal">
            <p className="rounded-lg border border-negative/30 bg-negative-soft p-3 text-fg">{refusal.message}</p>
            <p className="font-mono text-[11.5px] text-fg-muted">
              HTTP {refusal.status} · {refusal.code}
              {refusal.requestId ? ` · ${refusal.requestId}` : ""}
            </p>
            <p className="text-fg-muted">The refusal happens on the server, not in this page, so direct API calls are refused too. The attempt was recorded in the audit log.</p>
          </div>
        )}
        <div className="mt-5 flex justify-end">
          <Button size="sm" variant="secondary" onClick={() => setRefusal(null)}>
            Close
          </Button>
        </div>
      </Dialog>

      <Dialog open={!!stopFor} onClose={() => setStopFor(null)} title="Stop this rehearsal?">
        <p className="text-[13px] text-fg-muted">The rehearsal record is marked stopped and kept for audit. Nothing was ever running, so no positions or orders are affected.</p>
        <div className="mt-5 flex justify-end gap-2">
          <Button variant="ghost" size="sm" onClick={() => setStopFor(null)}>
            Cancel
          </Button>
          <Button variant="danger" size="sm" onClick={() => stopFor && stop(stopFor)} disabled={stopping}>
            Stop rehearsal
          </Button>
        </div>
      </Dialog>
    </>
  );
}
