"use client";
import { useCallback, useState } from "react";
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

const SPEEDS = [10, 30, 60, 120, 600] as const;

function CreateSession({ onCreated }: { onCreated: (id: string) => void }) {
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

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    if (!strategyId || version === null) return;
    setBusy(true);
    setErr(null);
    try {
      const r = await api<{ session: PaperSession }>("/paper/sessions", { body: { strategyId, version, name: name || undefined, capitalSol: capital, speed } });
      onCreated(r.session.id);
    } catch (e) {
      setErr(e as ApiError);
    } finally {
      setBusy(false);
    }
  }

  return (
    <Panel title="Start a demo replay session" description="Replays the recorded synthetic fixture through the same engine used by backtests, with a separate virtual account.">
      <form onSubmit={submit} className="space-y-4">
        <StrategyVersionPicker strategyId={strategyId} version={version} onChange={onPick} idPrefix="paper" />
        <div className="grid gap-3 sm:grid-cols-2">
          <Field label="Session name (optional)" htmlFor="paper-name">
            <input id="paper-name" className={inputClass} value={name} maxLength={80} onChange={(e) => setName(e.target.value)} placeholder="e.g. Momentum — morning replay" />
          </Field>
          <Field label="Virtual capital (SOL)" htmlFor="paper-capital" hint="0.1 – 1,000,000 SOL of virtual funds. Never connected to a wallet.">
            <input id="paper-capital" className={inputClass} inputMode="decimal" value={capital} onChange={(e) => setCapital(e.target.value)} required pattern="^\d+(\.\d{1,9})?$" />
          </Field>
        </div>
        <Field label="Replay speed">
          <Segmented label="Replay speed" value={speed} onChange={setSpeed} options={SPEEDS.map((s) => ({ value: s, label: `${s}×` }))} />
        </Field>
        <ErrorState error={err} />
        <div className="flex flex-wrap items-center justify-between gap-3">
          <p className="text-[12px] text-fg-subtle">Source: recorded synthetic fixture — labelled “Demo replay”, not live paper trading.</p>
          <Button type="submit" disabled={busy || !strategyId || version === null} data-testid="paper-start">
            <Play className="size-4" aria-hidden /> {busy ? "Starting…" : "Start demo replay"}
          </Button>
        </div>
      </form>
    </Panel>
  );
}

export default function PaperListPage() {
  const router = useRouter();
  const { data, error, loading, reload } = useApi<{ sessions: PaperSession[] }>("/paper/sessions", { pollMs: 2000 });
  const sessions = data?.sessions ?? [];

  return (
    <>
      <PageHeader
        eyebrow="Paper trading"
        title="Demo replay sessions"
        description="Virtual accounts that trade a recorded fixture in accelerated time. Virtual cash and tokens are completely separate from any real account. Live-data paper trading needs a market data provider, which is not configured."
        actions={<Badge variant="demo">Demo replay</Badge>}
      />
      <PageBody>
        <SyntheticNotice />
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
                          <SessionStatusBadge status={s.status} />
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
                            <span className="tabular">replay {utc(s.source.replayClockMs, { seconds: false })} UTC</span>
                            <span className="tabular">
                              {pct(s.progress, 0)} · {s.speed}×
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
