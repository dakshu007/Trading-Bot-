"use client";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { FlaskConical, GitCommitVertical, LineChart, PencilLine } from "lucide-react";
import { api, ApiError } from "@/lib/api";
import { useApi } from "@/lib/hooks";
import { bps, shortHash, sol, utc } from "@/lib/format";
import type { BacktestJob, DiffItem, StrategyDetail } from "@/lib/types-studio";
import { Badge, Button, ButtonLink } from "@/components/ui";
import { inputClass, PageBody, PageHeader, Panel, SyntheticNotice } from "@/components/app/Page";
import { ErrorState, LoadingBlock } from "@/components/app/States";
import { cn } from "@/lib/cn";
import { DiffList } from "./DiffList";

export function StrategyLineage({ id }: { id: string }) {
  const router = useRouter();
  const { data, error, loading, reload } = useApi<{ strategy: StrategyDetail }>(`/strategies/${id}`);
  const runs = useApi<{ backtests: BacktestJob[] }>("/backtests");
  const s = data?.strategy;
  const n = s?.versions.length ?? 0;
  const [selected, setSelected] = useState<number | null>(null);
  const [from, setFrom] = useState(1);
  const [to, setTo] = useState(1);
  const [busy, setBusy] = useState<string | null>(null);
  const [err, setErr] = useState<ApiError | null>(null);

  useEffect(() => {
    if (n) {
      setSelected((x) => x ?? n);
      setFrom(Math.max(1, n - 1));
      setTo(n);
    }
  }, [n]);

  const diff = useApi<{ diff: DiffItem[] }>(s && from !== to ? `/strategies/${id}/diff?from=${from}&to=${to}` : null);

  if (error) return <PageBody><ErrorState error={error} retry={reload} /></PageBody>;
  if (loading || !s) return <LoadingBlock label="Loading strategy…" />;
  const v = s.versions.find((x) => x.version === selected) ?? s.versions[s.versions.length - 1]!;
  const myRuns = (runs.data?.backtests ?? []).filter((b) => b.summary.strategyId === id);

  async function start(kind: "backtest" | "paper", version: number) {
    setBusy(kind);
    setErr(null);
    try {
      if (kind === "backtest") {
        const r = await api<{ id: string }>("/backtests", { body: { strategyId: id, version, capitalSol: "10" } });
        router.push(`/backtests/${r.id}`);
      } else {
        const r = await api<{ session: { id: string } }>("/paper/sessions", { body: { strategyId: id, version, capitalSol: "10" } });
        router.push(`/paper/${r.session.id}`);
      }
    } catch (e) {
      setErr(e as ApiError);
      setBusy(null);
    }
  }

  return (
    <>
      <PageHeader
        eyebrow={
          <span>
            <Link href="/studio" className="hover:text-fg">
              Strategies
            </Link>{" "}
            / <span className="font-mono normal-case tracking-normal">{s.id}</span>
          </span>
        }
        title={s.name}
        description={`${n} immutable version${n === 1 ? "" : "s"} · created ${utc(s.createdMs, { seconds: false })} UTC. Every change creates a new content-hashed revision; earlier versions never change.`}
        actions={
          <ButtonLink href={`/studio?strategy=${s.id}&version=${v.version}`} size="sm">
            <PencilLine className="size-3.5" aria-hidden /> Open v{v.version} in Studio
          </ButtonLink>
        }
      />
      <PageBody>
        {err && <ErrorState error={err} retry={() => setErr(null)} />}
        <div className="grid gap-6 lg:grid-cols-[300px_minmax(0,1fr)]">
          <Panel title="Lineage" bodyClassName="p-2">
            <ol className="space-y-1" aria-label="Versions">
              {[...s.versions].reverse().map((x) => (
                <li key={x.version}>
                  <button
                    type="button"
                    onClick={() => setSelected(x.version)}
                    aria-current={x.version === v.version ? "true" : undefined}
                    className={cn("flex w-full items-start gap-2.5 rounded-lg px-2.5 py-2 text-left hover:bg-white/[0.04]", x.version === v.version && "bg-accent-soft/40 ring-1 ring-inset ring-accent/25")}
                  >
                    <GitCommitVertical className={cn("mt-0.5 size-4 shrink-0", x.version === v.version ? "text-accent" : "text-fg-subtle")} aria-hidden />
                    <span className="min-w-0 flex-1">
                      <span className="flex items-center gap-1.5">
                        <span className="font-mono text-[12px] font-semibold text-fg">v{x.version}</span>
                        <Badge variant={x.source === "assistant" ? "accent" : x.source === "template" ? "neutral" : "neutral"}>{x.source}</Badge>
                        {x.parent !== null && <span className="font-mono text-[10.5px] text-fg-subtle">← v{x.parent}</span>}
                      </span>
                      <span className="mt-0.5 block truncate text-[12px] text-fg-muted">{x.note || "—"}</span>
                      <span className="block font-mono text-[10.5px] text-fg-subtle">
                        {shortHash(x.hash, 8)} · {utc(x.createdMs, { seconds: false })}
                      </span>
                    </span>
                  </button>
                </li>
              ))}
            </ol>
          </Panel>

          <div className="min-w-0 space-y-6">
            <Panel
              title={`Version ${v.version}`}
              description={<span className="break-all font-mono text-[11px]">{v.hash}</span>}
              actions={
                <>
                  <Button size="sm" variant="secondary" onClick={() => start("paper", v.version)} disabled={!!busy}>
                    <LineChart className="size-3.5" aria-hidden /> Demo paper
                  </Button>
                  <Button size="sm" onClick={() => start("backtest", v.version)} disabled={!!busy}>
                    <FlaskConical className="size-3.5" aria-hidden /> {busy === "backtest" ? "Starting…" : "Run backtest"}
                  </Button>
                </>
              }
            >
              <div className="grid gap-5 md:grid-cols-2">
                <div>
                  <p className="mb-1.5 text-[11px] font-semibold uppercase tracking-[0.12em] text-fg-subtle">Rules</p>
                  <ul className="space-y-1">
                    {v.rules.map((r) => (
                      <li key={r.id} className="flex gap-2 text-[12.5px] text-fg">
                        <span className="mt-0.5 shrink-0 rounded bg-white/[0.06] px-1 font-mono text-[10px] text-fg-muted">{r.id}</span>
                        {r.description}
                      </li>
                    ))}
                  </ul>
                </div>
                <div>
                  <p className="mb-1.5 text-[11px] font-semibold uppercase tracking-[0.12em] text-fg-subtle">Policy in plain words</p>
                  <ul className="list-disc space-y-1 pl-4 text-[12.5px] text-fg-muted marker:text-fg-subtle">
                    {v.policyLines.map((l, i) => (
                      <li key={i}>{l}</li>
                    ))}
                  </ul>
                </div>
              </div>
              {v.provenance && (
                <p className="mt-4 border-t border-line pt-3 font-mono text-[11px] text-fg-subtle">
                  provenance: {v.provenance.mock ? "mock model" : v.provenance.provider} · routed to {v.provenance.routedModelId} · {v.provenance.profileLabel} · {v.provenance.promptVersion} · task {v.provenance.task}
                </p>
              )}
            </Panel>

            <Panel
              title="Compare versions"
              actions={
                <div className="flex items-center gap-1.5 text-[12px]">
                  <label htmlFor="lin-from" className="sr-only">
                    From
                  </label>
                  <select id="lin-from" className={cn(inputClass, "h-8 w-auto")} value={from} onChange={(e) => setFrom(Number(e.target.value))}>
                    {s.versions.map((x) => (
                      <option key={x.version} value={x.version}>
                        v{x.version}
                      </option>
                    ))}
                  </select>
                  <span className="text-fg-subtle">→</span>
                  <label htmlFor="lin-to" className="sr-only">
                    To
                  </label>
                  <select id="lin-to" className={cn(inputClass, "h-8 w-auto")} value={to} onChange={(e) => setTo(Number(e.target.value))}>
                    {s.versions.map((x) => (
                      <option key={x.version} value={x.version}>
                        v{x.version}
                      </option>
                    ))}
                  </select>
                </div>
              }
            >
              {n < 2 ? <p className="text-[12.5px] text-fg-subtle">Only one version so far. Edit it in the Studio and save to create v2.</p> : from === to ? <p className="text-[12.5px] text-fg-subtle">Pick two different versions.</p> : diff.error ? <ErrorState error={diff.error} /> : diff.data ? <DiffList items={diff.data.diff} /> : <LoadingBlock label="Loading diff…" />}
            </Panel>

            <Panel title="Test runs of this strategy" bodyClassName="p-0">
              <SyntheticNotice className="m-3">Backtests below replay synthetic fixture data.</SyntheticNotice>
              {myRuns.length === 0 ? (
                <p className="px-4 pb-4 text-[12.5px] text-fg-subtle">No backtests yet.</p>
              ) : (
                <ul className="divide-y divide-line/60">
                  {myRuns.map((b) => (
                    <li key={b.id}>
                      <Link href={`/backtests/${b.id}`} className="flex items-center gap-3 px-4 py-2 text-[12.5px] hover:bg-white/[0.02]">
                        <span className="font-mono text-[11.5px] text-accent">{b.id}</span>
                        <span className="font-mono text-[11px] text-fg-subtle">v{b.summary.version}</span>
                        <span className="text-fg-muted">{b.status}</span>
                        <span className="ml-auto tabular">{b.summary.netPnlAtomic !== undefined ? sol(b.summary.netPnlAtomic, 3, { sign: true }) : "—"}</span>
                        <span className="w-20 text-right tabular text-fg-muted">{b.summary.netReturnBps !== undefined ? bps(b.summary.netReturnBps, { sign: true }) : "—"}</span>
                      </Link>
                    </li>
                  ))}
                </ul>
              )}
            </Panel>
          </div>
        </div>
      </PageBody>
    </>
  );
}
