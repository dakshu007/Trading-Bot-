"use client";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect, useMemo, useState } from "react";
import { FlaskConical, Play } from "lucide-react";
import { api, ApiError } from "@/lib/api";
import { useApi } from "@/lib/hooks";
import { ago, bps, pct, shortHash, sol, tone } from "@/lib/format";
import type { BacktestJob, Meta, StrategyDetail, StrategySummary } from "@/lib/types-studio";
import { Badge, Button, ButtonLink } from "@/components/ui";
import { Field, inputClass, PageBody, PageHeader, Panel, SyntheticNotice, Table, td, th } from "@/components/app/Page";
import { EmptyState, ErrorState, LoadingBlock } from "@/components/app/States";
import { cn } from "@/lib/cn";

function statusBadge(s: string) {
  if (s === "completed") return <Badge variant="positive">Completed</Badge>;
  if (s === "running") return <Badge variant="accent">Running</Badge>;
  if (s === "cancelled") return <Badge variant="warning">Cancelled</Badge>;
  return <Badge variant="negative">{s}</Badge>;
}

function NewBacktest({ strategies, meta, onCreated }: { strategies: StrategySummary[]; meta: Meta | null; onCreated: (id: string) => void }) {
  const [sid, setSid] = useState(strategies[0]?.id ?? "");
  const [detail, setDetail] = useState<StrategyDetail | null>(null);
  const [version, setVersion] = useState<number>(1);
  const [capital, setCapital] = useState("10");
  const [cost, setCost] = useState("fixture-cost-v1");
  const [seed, setSeed] = useState("42");
  const [latency, setLatency] = useState("");
  const [failure, setFailure] = useState("");
  const [inSample, setInSample] = useState("70");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<ApiError | null>(null);

  useEffect(() => {
    if (!sid) return;
    let live = true;
    api<{ strategy: StrategyDetail }>(`/strategies/${sid}`)
      .then((r) => {
        if (!live) return;
        setDetail(r.strategy);
        setVersion(r.strategy.versions[r.strategy.versions.length - 1]?.version ?? 1);
      })
      .catch((e) => setErr(e));
    return () => {
      live = false;
    };
  }, [sid]);

  const seedN = Number(seed);
  const inS = Number(inSample);
  const latN = latency === "" ? null : Number(latency);
  const failN = failure === "" ? null : Number(failure);
  const valid = !!sid && /^\d+(\.\d+)?$/.test(capital) && Number(capital) >= 0.1 && Number.isInteger(seedN) && seedN >= 0 && inS >= 10 && inS <= 90 && (latN === null || (latN >= 0 && latN <= 60000)) && (failN === null || (failN >= 0 && failN <= 100));

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    if (!valid) return;
    setBusy(true);
    setErr(null);
    try {
      const r = await api<{ id: string }>("/backtests", {
        body: {
          strategyId: sid,
          version,
          capitalSol: capital,
          costProfileId: cost,
          seed: seedN,
          latencyOverrideMs: latN ?? undefined,
          failureOverridePpm: failN === null ? undefined : Math.round(failN * 10_000),
          inSampleBps: Math.round(inS * 100),
        },
      });
      onCreated(r.id);
    } catch (e) {
      setErr(e as ApiError);
      setBusy(false);
    }
  }

  const profile = meta?.costProfiles.find((c) => c.id === cost);
  return (
    <form onSubmit={submit} className="space-y-4">
      <div className="grid gap-3 sm:grid-cols-2">
        <Field label="Strategy" htmlFor="bt-strategy">
          <select id="bt-strategy" className={inputClass} value={sid} onChange={(e) => setSid(e.target.value)}>
            {strategies.map((s) => (
              <option key={s.id} value={s.id}>
                {s.name}
              </option>
            ))}
          </select>
        </Field>
        <Field label="Version (immutable)" htmlFor="bt-version">
          <select id="bt-version" className={inputClass} value={version} onChange={(e) => setVersion(Number(e.target.value))}>
            {(detail?.versions ?? []).map((v) => (
              <option key={v.version} value={v.version}>
                v{v.version} · {shortHash(v.hash, 6)} · {v.note || v.source}
              </option>
            ))}
          </select>
        </Field>
        <Field label="Virtual capital" htmlFor="bt-capital" hint="0.1 – 1,000,000 SOL of virtual funds.">
          <div className="relative">
            <input id="bt-capital" className={cn(inputClass, "pr-12")} inputMode="decimal" value={capital} onChange={(e) => setCapital(e.target.value)} />
            <span className="absolute right-3 top-1/2 -translate-y-1/2 text-[11px] text-fg-subtle">SOL</span>
          </div>
        </Field>
        <Field label="Cost & execution profile" htmlFor="bt-cost" hint={profile ? `Delay ${profile.delayMs}–${profile.delayMs + profile.delayJitterMs} ms · failure ${(profile.failurePpm / 10_000).toFixed(1)}% · quote TTL ${profile.quoteTtlMs} ms` : undefined}>
          <select id="bt-cost" className={inputClass} value={cost} onChange={(e) => setCost(e.target.value)}>
            {(meta?.costProfiles ?? [{ id: "fixture-cost-v1", label: "Base" }]).map((c) => (
              <option key={c.id} value={c.id}>
                {c.label} ({c.id})
              </option>
            ))}
          </select>
        </Field>
        <Field label="Seed" htmlFor="bt-seed" hint="Same seed + config + data ⇒ identical decisions and ledger.">
          <input id="bt-seed" className={inputClass} inputMode="numeric" value={seed} onChange={(e) => setSeed(e.target.value)} />
        </Field>
        <Field label="In-sample share" htmlFor="bt-is" hint="The rest of the interval is reported separately as out-of-sample.">
          <div className="relative">
            <input id="bt-is" className={cn(inputClass, "pr-8")} inputMode="numeric" value={inSample} onChange={(e) => setInSample(e.target.value)} />
            <span className="absolute right-3 top-1/2 -translate-y-1/2 text-[11px] text-fg-subtle">%</span>
          </div>
        </Field>
        <Field label="Latency override (optional)" htmlFor="bt-lat" hint="Fixed order delay for sensitivity tests.">
          <div className="relative">
            <input id="bt-lat" className={cn(inputClass, "pr-10")} inputMode="numeric" placeholder="profile default" value={latency} onChange={(e) => setLatency(e.target.value)} />
            <span className="absolute right-3 top-1/2 -translate-y-1/2 text-[11px] text-fg-subtle">ms</span>
          </div>
        </Field>
        <Field label="Failure rate override (optional)" htmlFor="bt-fail" hint="Share of simulated transactions that fail.">
          <div className="relative">
            <input id="bt-fail" className={cn(inputClass, "pr-8")} inputMode="decimal" placeholder="profile default" value={failure} onChange={(e) => setFailure(e.target.value)} />
            <span className="absolute right-3 top-1/2 -translate-y-1/2 text-[11px] text-fg-subtle">%</span>
          </div>
        </Field>
      </div>
      {err && <ErrorState error={err} />}
      <div className="flex items-center gap-3">
        <Button type="submit" disabled={!valid || busy} data-testid="start-backtest">
          <Play className="size-4" aria-hidden /> {busy ? "Starting…" : "Run backtest"}
        </Button>
        {!valid && <span className="text-[12px] text-fg-subtle">Check the highlighted values.</span>}
      </div>
    </form>
  );
}

export default function BacktestsPage() {
  const router = useRouter();
  const list = useApi<{ backtests: BacktestJob[] }>("/backtests", { pollMs: 4000 });
  const strategies = useApi<{ strategies: StrategySummary[] }>("/strategies");
  const meta = useApi<Meta>("/meta");
  const [showForm, setShowForm] = useState(false);
  const rows = useMemo(() => list.data?.backtests ?? [], [list.data]);

  return (
    <>
      <PageHeader
        eyebrow="Research"
        title="Backtesting Lab"
        description="Replay an immutable strategy version over the recorded fixture with delays, fees, slippage and failures. Runs are reproducible and never change once finished."
        actions={
          <Button onClick={() => setShowForm((s) => !s)} disabled={!strategies.data?.strategies.length} aria-expanded={showForm}>
            <FlaskConical className="size-4" aria-hidden /> New backtest
          </Button>
        }
      />
      <PageBody>
        <SyntheticNotice />
        {showForm && strategies.data && strategies.data.strategies.length > 0 && (
          <Panel title="New backtest" description={meta.data ? `Dataset ${meta.data.dataset.id} · ${meta.data.dataset.eventCount.toLocaleString()} events · hash ${shortHash(meta.data.dataset.hash)}` : undefined}>
            <NewBacktest strategies={strategies.data.strategies} meta={meta.data} onCreated={(id) => router.push(`/backtests/${id}`)} />
          </Panel>
        )}
        {list.error && <ErrorState error={list.error} retry={list.reload} />}
        {list.loading && !list.data ? (
          <LoadingBlock label="Loading runs…" />
        ) : rows.length === 0 ? (
          <EmptyState
            title="No backtests yet"
            body={strategies.data?.strategies.length ? "Run one from the button above, or from Strategy Studio after saving a version." : "Save a strategy version in Strategy Studio first; tests always run an immutable revision."}
            action={<ButtonLink href="/studio" variant="secondary" size="sm">Open Strategy Studio</ButtonLink>}
          />
        ) : (
          <Panel title={`Runs (${rows.length})`} bodyClassName="p-0">
            <Table>
              <thead>
                <tr>
                  <th className={th}>Run</th>
                  <th className={th}>Strategy</th>
                  <th className={th}>Status</th>
                  <th className={cn(th, "text-right")}>Net P&amp;L</th>
                  <th className={cn(th, "text-right")}>Net return</th>
                  <th className={cn(th, "text-right")}>Trades</th>
                  <th className={cn(th, "text-right")}>Win rate</th>
                  <th className={cn(th, "text-right")}>Max DD</th>
                  <th className={th}>Costs</th>
                  <th className={th}>Created</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((b) => {
                  const s = b.summary;
                  const done = b.status === "completed" || b.status === "cancelled";
                  return (
                    <tr key={b.id} className="hover:bg-white/[0.02]">
                      <td className={td}>
                        <Link href={`/backtests/${b.id}`} className="font-mono text-[12px] text-accent hover:underline">
                          {b.id}
                        </Link>
                      </td>
                      <td className={td}>
                        <Link href={`/strategies/${s.strategyId}`} className="text-fg hover:text-accent">
                          {s.strategyName}
                        </Link>{" "}
                        <span className="font-mono text-[11px] text-fg-subtle">v{s.version}</span>
                      </td>
                      <td className={td}>
                        {statusBadge(b.status)}
                        {b.status === "running" && <span className="ml-2 font-mono text-[11px] text-fg-subtle">{Math.round(b.progress * 100)}%</span>}
                      </td>
                      <td className={cn(td, "text-right", tone(Number(s.netPnlAtomic ?? 0)) === "pos" ? "text-positive" : tone(Number(s.netPnlAtomic ?? 0)) === "neg" ? "text-negative" : "")}>{done && s.netPnlAtomic !== undefined ? sol(s.netPnlAtomic, 3, { sign: true }) : "—"}</td>
                      <td className={cn(td, "text-right")}>{done && s.netReturnBps !== undefined ? bps(s.netReturnBps, { sign: true }) : "—"}</td>
                      <td className={cn(td, "text-right")}>{done ? (s.trades ?? "—") : "—"}</td>
                      <td className={cn(td, "text-right")}>{done && s.winRate !== undefined ? pct(s.winRate, 0) : "—"}</td>
                      <td className={cn(td, "text-right")}>{done && s.maxDrawdownBps !== undefined ? bps(s.maxDrawdownBps) : "—"}</td>
                      <td className={cn(td, "font-mono text-[11px] text-fg-muted")}>{s.costProfileId ?? "—"}</td>
                      <td className={cn(td, "text-fg-muted")}>{ago(b.createdMs)}</td>
                    </tr>
                  );
                })}
              </tbody>
            </Table>
          </Panel>
        )}
      </PageBody>
    </>
  );
}
