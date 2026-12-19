"use client";
import { Suspense, useCallback, useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { Play, Radio } from "lucide-react";
import { api, ApiError } from "@/lib/api";
import { useApi } from "@/lib/hooks";
import { PageHeader, PageBody, SyntheticNotice, Panel, Field, inputClass, Segmented } from "@/components/app/Page";
import { ErrorState, EmptyState, Skeleton } from "@/components/app/States";
import { Badge, Button } from "@/components/ui";
import { SessionStatusBadge, StrategyVersionPicker } from "@/components/ops/common";
import { bps, pct, shortHash, sol, toBig, utc } from "@/lib/format";
import { cn } from "@/lib/cn";
import type { PaperSession } from "@/lib/types-ops";
import { LiveNotice, PoolPicker, useProviders } from "@/components/live/LiveBits";
import { useSearchParams } from "next/navigation";

const SPEEDS = [10, 30, 60, 120, 600] as const;

function CreateSession({ onCreated }: { onCreated: (id: string) => void }) {
  const providers = useProviders();
  const liveOn = !!providers.data?.marketData.configured;
  const params = useSearchParams();
  const presetPool = params.get("pool");
  const [source, setSource] = useState<"fixture" | "live">(presetPool ? "live" : "fixture");
  const [pools, setPools] = useState<string[]>(presetPool ? [presetPool] : []);
  const [pickerKey, setPickerKey] = useState(0);
  const [strategyId, setStrategyId] = useState("");
  const [version, setVersion] = useState<number | null>(null);
  const [name, setName] = useState("");
  const [capital, setCapital] = useState("10");
  const [speed, setSpeed] = useState<number>(60);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<ApiError | null>(null);
  const onPick = useCallback((s: string, v: number | null) => {
    setStrategyId(s);
    setVersion(v);
  }, []);

  const live = source === "live";
  async function submit(e: React.FormEvent) {
    e.preventDefault();
    if (!strategyId || version === null) return;
    setBusy(true);
    setErr(null);
    try {
      const body = live
        ? { strategyId, version, name: name || undefined, capitalSol: capital, source: "live", pools }
        : { strategyId, version, name: name || undefined, capitalSol: capital, speed };
      const r = await api<{ session: PaperSession }>("/paper/sessions", { body });
      onCreated(r.session.id);
    } catch (e) {
      setErr(e as ApiError);
    } finally {
      setBusy(false);
    }
  }

  async function makeLiveVersion() {
    if (!strategyId || version === null) return;
    setBusy(true);
    setErr(null);
    try {
      const r = await api<{ version: { version: number } }>(`/strategies/${strategyId}/live-variant`, { body: { version } });
      setVersion(r.version.version);
      setPickerKey((k) => k + 1);
    } catch (e) {
      setErr(e as ApiError);
    } finally {
      setBusy(false);
    }
  }

  return (
    <Panel
      title={live ? "Start a live paper session" : "Start a demo replay session"}
      description={
        live
          ? "Real Solana trades drive the same engine in real time. Fills are simulated and funds are virtual; nothing is ever sent to a wallet or exchange."
          : "Replays the recorded synthetic fixture through the same engine used by backtests, with a separate virtual account."
      }
    >
      <form onSubmit={submit} className="space-y-4">
        <Field label="Market data">
          <Segmented
            label="Market data source"
            value={source}
            onChange={(v) => setSource(v)}
            options={[
              { value: "fixture", label: "Demo replay (synthetic)" },
              { value: "live", label: "Live paper (real data)" },
            ]}
          />
        </Field>
        {live && !liveOn && (
          <p className="rounded-lg border border-line bg-white/[0.02] px-3 py-2.5 text-[12.5px] text-fg-muted" data-testid="live-off">
            Live market data is off. Restart with <code className="font-mono text-fg">pnpm dev:live</code> to stream real Solana trades from the free GeckoTerminal API (no key needed).
          </p>
        )}
        <StrategyVersionPicker key={pickerKey} strategyId={strategyId} version={version} onChange={onPick} idPrefix="paper" />
        <div className="grid gap-3 sm:grid-cols-2">
          <Field label="Session name (optional)" htmlFor="paper-name">
            <input id="paper-name" className={inputClass} value={name} maxLength={80} onChange={(e) => setName(e.target.value)} placeholder="e.g. Momentum — morning replay" />
          </Field>
          <Field label="Virtual capital (SOL)" htmlFor="paper-capital" hint="0.1 – 1,000,000 SOL of virtual funds. Never connected to a wallet.">
            <input id="paper-capital" className={inputClass} inputMode="decimal" value={capital} onChange={(e) => setCapital(e.target.value)} required pattern="^\d+(\.\d{1,9})?$" />
          </Field>
        </div>
        {live && liveOn ? (
          <Field label="Pools to watch (1–3)">
            <PoolPicker selected={pools} onChange={setPools} />
          </Field>
        ) : !live ? (
          <Field label="Replay speed">
            <Segmented label="Replay speed" value={speed} onChange={setSpeed} options={SPEEDS.map((s) => ({ value: s, label: `${s}×` }))} />
          </Field>
        ) : null}
        <ErrorState error={err} />
        {err?.code === "no_live_venue" && (
          <div className="flex flex-wrap items-center gap-3 rounded-lg border border-accent/25 bg-accent-soft px-3 py-2.5 text-[12.5px]">
            <span className="flex-1">This version targets fixture venues. A live-data version maps them to real venue families and widens the data-age limit to 120 s for polling delay. It is saved as a new immutable version you can diff.</span>
            <Button size="sm" variant="secondary" onClick={makeLiveVersion} disabled={busy} data-testid="make-live-version">
              Create live-data version
            </Button>
          </div>
        )}
        <div className="flex flex-wrap items-center justify-between gap-3">
          <p className="text-[12px] text-fg-subtle">
            {live ? "Source: GeckoTerminal public API — labelled “Live paper”. Simulated fills, virtual funds." : "Source: recorded synthetic fixture — labelled “Demo replay”, not live paper trading."}
          </p>
          <Button type="submit" disabled={busy || !strategyId || version === null || (live && (!liveOn || pools.length === 0))} data-testid="paper-start">
            <Play className="size-4" aria-hidden /> {busy ? "Starting…" : live ? "Start live paper" : "Start demo replay"}
          </Button>
        </div>
      </form>
    </Panel>
  );
}

export default function PaperListPage() {
  return (
    <Suspense fallback={null}>
      <PaperList />
    </Suspense>
  );
}

function PaperList() {
  const router = useRouter();
  const providers = useProviders();
  const liveOn = !!providers.data?.marketData.configured;
  const { data, error, loading, reload } = useApi<{ sessions: PaperSession[] }>("/paper/sessions", { pollMs: 2000 });
  const sessions = data?.sessions ?? [];

  return (
    <>
      <PageHeader
        eyebrow="Paper trading"
        title="Paper sessions"
        description={
          liveOn
            ? "Virtual accounts that trade either a recorded synthetic fixture (demo replay) or real Solana trades in real time (live paper). Virtual cash and tokens are completely separate from any real account."
            : "Virtual accounts that trade a recorded fixture in accelerated time. Virtual cash and tokens are completely separate from any real account. Live paper needs the market data provider (pnpm dev:live)."
        }
        actions={
          <>
            <Badge variant="demo">Demo replay</Badge>
            {liveOn && <Badge variant="accent">Live paper available</Badge>}
          </>
        }
      />
      <PageBody>
        {liveOn ? <LiveNotice>Demo replay sessions use synthetic data; live paper sessions use real Solana trades from GeckoTerminal. Every session card shows which one it is.</LiveNotice> : <SyntheticNotice />}
        <div className="grid gap-6 xl:grid-cols-[420px_minmax(0,1fr)]">
          <CreateSession onCreated={(id) => router.push(`/paper/${id}`)} />
          <section aria-labelledby="sessions-h" className="min-w-0 space-y-3">
            <h2 id="sessions-h" className="text-[13px] font-semibold">
              Sessions
            </h2>
            <ErrorState error={error} retry={reload} />
            {loading && !data ? (
              <Skeleton className="h-24 w-full" />
            ) : sessions.length === 0 ? (
              <EmptyState icon={<Radio className="size-5" aria-hidden />} title="No sessions yet" body="Start a demo replay to watch a strategy trade virtual funds event by event." />
            ) : (
              <ul className="grid gap-3 lg:grid-cols-2">
                {sessions.map((s) => {
                  const pnl = toBig(s.account.equityAtomic) - toBig(s.account.initialAtomic);
                  return (
                    <li key={s.id}>
                      <Link href={`/paper/${s.id}`} className="block rounded-xl border border-line bg-surface/60 p-4 transition-colors hover:border-line-strong hover:bg-surface focus-visible:outline-2 focus-visible:outline-accent">
                        <div className="flex items-start justify-between gap-3">
                          <div className="min-w-0">
                            <div className="truncate text-[14px] font-semibold">{s.name}</div>
                            <div className="mt-0.5 font-mono text-[11px] text-fg-subtle">
                              {s.id} · v{s.version} · {shortHash(s.hash)}
                            </div>
                          </div>
                          <div className="flex shrink-0 flex-col items-end gap-1">
                            <SessionStatusBadge status={s.status} />
                            <Badge variant={s.modeLabel === "Live paper" ? "accent" : "demo"}>{s.modeLabel}</Badge>
                          </div>
                        </div>
                        <div className="mt-3 grid grid-cols-3 gap-2 text-[12px]">
                          <div>
                            <div className="text-fg-subtle">Equity</div>
                            <div className="tabular font-medium">{sol(s.account.equityAtomic, 3)}</div>
                          </div>
                          <div>
                            <div className="text-fg-subtle">P&amp;L</div>
                            <div className={cn("tabular font-medium", pnl > 0n ? "text-positive" : pnl < 0n ? "text-negative" : "")}>
                              {sol(pnl, 3, { sign: true })} <span className="text-fg-subtle">({bps(s.metrics.netReturnBps, { sign: true })})</span>
                            </div>
                          </div>
                          <div>
                            <div className="text-fg-subtle">Open</div>
                            <div className="tabular">{s.positions.length} positions</div>
                          </div>
                        </div>
                        <div className="mt-3">
                          <div className="flex justify-between text-[11px] text-fg-subtle">
                            <span className="tabular">
                              {s.modeLabel === "Live paper" ? "real time" : "replay"} {utc(s.source.replayClockMs, { seconds: false })} UTC
                            </span>
                            <span className="tabular">
                              {pct(s.progress, 0)} · {s.modeLabel === "Live paper" ? "24 h max" : `${s.speed}×`}
                            </span>
                          </div>
                          <div className="mt-1 h-1 overflow-hidden rounded-full bg-white/[0.06]" role="progressbar" aria-label="Replay progress" aria-valuenow={Math.round(s.progress * 100)} aria-valuemin={0} aria-valuemax={100}>
                            <div className="h-full rounded-full bg-accent/70" style={{ width: `${s.progress * 100}%` }} />
                          </div>
                        </div>
                      </Link>
                    </li>
                  );
                })}
              </ul>
            )}
          </section>
        </div>
      </PageBody>
    </>
  );
}
