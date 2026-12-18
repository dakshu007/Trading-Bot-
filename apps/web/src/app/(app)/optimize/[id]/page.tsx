"use client";
import { use, useState } from "react";
import Link from "next/link";
import { AlertTriangle, ArrowLeft, Check, GitBranchPlus, Lock, Trophy } from "lucide-react";
import { api, ApiError } from "@/lib/api";
import { useApi } from "@/lib/hooks";
import { PageHeader, PageBody, SyntheticNotice, Panel, Stat, Table, th, td } from "@/components/app/Page";
import { Dialog } from "@/components/app/Dialog";
import { ErrorState, LoadingBlock } from "@/components/app/States";
import { Badge, Button } from "@/components/ui";
import { Mono } from "@/components/ops/common";
import { displayValue, pathLabel } from "@/components/ops/params";
import { bps, duration, num, pct, shortHash, sol, utcTime } from "@/lib/format";
import { cn } from "@/lib/cn";
import type { Candidate, ExperimentResult, ExperimentSummary, JobView, StrategyDetail, WindowScore } from "@/lib/types-ops";

function Ret({ w }: { w: WindowScore | null }) {
  if (!w) return <span className="text-fg-subtle">—</span>;
  return <span className={w.returnBps > 0 ? "text-positive" : w.returnBps < 0 ? "text-negative" : "text-fg-muted"}>{bps(w.returnBps, { sign: true })}</span>;
}

function WindowCells({ w, highlight }: { w: WindowScore; highlight?: boolean }) {
  return (
    <>
      <td className={cn(td, "text-right")}>
        <Ret w={w} />
      </td>
      <td className={cn(td, "text-right text-fg-muted")}>{bps(w.maxDrawdownBps)}</td>
      <td className={cn(td, "text-right text-fg-muted")}>{w.trades}</td>
      <td className={cn(td, "text-right", highlight && "font-semibold text-fg")}>{w.trades === 0 ? <span title="No closed trades: score is 0 by definition">0 · no trades</span> : num(w.score, 2)}</td>
    </>
  );
}

function HoldoutCard({ title, c, tone }: { title: string; c: Candidate | undefined; tone: "base" | "sel" }) {
  const h = c?.holdout ?? null;
  return (
    <div className={cn("rounded-xl border p-4", tone === "sel" ? "border-accent/30 bg-accent-soft/30" : "border-line bg-surface/60")}>
      <div className="flex items-center justify-between">
        <div className="text-[12px] font-medium uppercase tracking-[0.1em] text-fg-subtle">{title}</div>
        {c && <Mono className="text-[11px]">{c.id}</Mono>}
      </div>
      {h ? (
        <dl className="mt-3 grid grid-cols-2 gap-x-4 gap-y-2 text-[13px]">
          <dt className="text-fg-muted">Net return</dt>
          <dd className="tabular text-right">
            <Ret w={h} />
          </dd>
          <dt className="text-fg-muted">Net P&amp;L</dt>
          <dd className="tabular text-right">{sol(h.netPnlAtomic, 3, { sign: true })}</dd>
          <dt className="text-fg-muted">Max drawdown</dt>
          <dd className="tabular text-right">{bps(h.maxDrawdownBps)}</dd>
          <dt className="text-fg-muted">Closed trades</dt>
          <dd className="tabular text-right">{h.trades}</dd>
          <dt className="text-fg-muted">Win rate</dt>
          <dd className="tabular text-right">{h.winRate === null ? "—" : pct(h.winRate, 0)}</dd>
          <dt className="text-fg-muted">Score</dt>
          <dd className="tabular text-right">{num(h.score, 2)}</dd>
        </dl>
      ) : (
        <p className="mt-3 text-[12.5px] text-fg-subtle">Not evaluated on the holdout.</p>
      )}
    </div>
  );
}

export default function ExperimentPage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params);
  const [poll, setPoll] = useState(true);
  const { data, error, loading, reload } = useApi<JobView<ExperimentResult, ExperimentSummary>>(`/experiments/${encodeURIComponent(id)}`, { pollMs: poll ? 1500 : undefined });
  const strat = useApi<{ strategy: StrategyDetail }>(data ? `/strategies/${data.summary.strategyId}` : null);
  const [saveFor, setSaveFor] = useState<Candidate | null>(null);
  const [note, setNote] = useState("");
  const [saving, setSaving] = useState(false);
  const [saveErr, setSaveErr] = useState<ApiError | null>(null);
  const [saved, setSaved] = useState<Record<string, number>>({});

  if (data && data.status !== "running" && poll) setPoll(false);
  if (loading && !data) return <LoadingBlock label="Loading experiment…" />;
  if (!data)
    return (
      <PageBody>
        <ErrorState error={error} retry={reload} />
      </PageBody>
    );

  const sum = data.summary;
  const base = strat.data?.strategy.versions.find((v) => v.version === sum.version) ?? null;
  const r = data.result;
  const sel = r?.candidates.find((c) => c.id === r.selectedId);
  const baseline = r?.candidates.find((c) => c.isBaseline);
  const winners = r ? [...r.candidates].sort((a, b) => b.validation.score - a.validation.score) : [];

  async function save() {
    if (!saveFor) return;
    setSaving(true);
    setSaveErr(null);
    try {
      const assign = saveFor.assignments.map(([p, v]) => `${pathLabel(p, base)} = ${displayValue(p, v, base)}`).join(", ");
      const res = await api<{ version: { version: number } }>(`/strategies/${sum.strategyId}/versions`, {
        body: { doc: saveFor.doc, source: "manual", parentVersion: sum.version, note: note.trim() || `From experiment ${id} candidate ${saveFor.id}: ${assign}` },
      });
      setSaved({ ...saved, [saveFor.id]: res.version.version });
      setSaveFor(null);
      setNote("");
    } catch (e) {
      setSaveErr(e as ApiError);
    } finally {
      setSaving(false);
    }
  }

  return (
    <>
      <PageHeader
        eyebrow={
          <Link href="/optimize" className="inline-flex items-center gap-1 hover:text-fg">
            <ArrowLeft className="size-3" aria-hidden /> Optimization Lab
          </Link>
        }
        title={`Experiment ${id}`}
        description={
          <span className="inline-flex flex-wrap items-center gap-2">
            <Link href={`/strategies/${sum.strategyId}`} className="hover:text-fg">
              {sum.strategyName} · v{sum.version}
            </Link>
            <Mono className="text-[11px]">{shortHash(sum.hash)}</Mono>
            <span>· objective {sum.objective === "net_return" ? "net return" : "return ÷ drawdown"}</span>
          </span>
        }
        actions={data.status === "running" ? <Badge variant="accent">running…</Badge> : data.status === "failed" ? <Badge variant="negative">failed</Badge> : <Badge variant="positive">completed</Badge>}
      />
      <PageBody>
        <SyntheticNotice />
        {data.status === "running" && (
          <div role="status" className="rounded-xl border border-line bg-surface/60 p-4 text-[13px] text-fg-muted">
            Running candidates on the training and validation windows in parallel…
            <div className="mt-2 h-1 overflow-hidden rounded-full bg-white/[0.06]">
              <div className="h-full w-1/3 animate-[sweep_1.6s_ease-in-out_infinite] rounded-full bg-accent/70" />
            </div>
          </div>
        )}
        {data.error && <ErrorState error={new Error(data.error)} />}

        {r && (
          <>
            <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
              <Stat label="Candidates" value={r.candidates.length - 1} sub="+ baseline" />
              <Stat label="Holdout evaluations" value={r.holdoutEvaluations} sub="baseline + selected only" />
              <Stat label="Selected" value={sel?.isBaseline ? "Baseline" : (sel?.id ?? "—")} sub="best validation score" />
              <Stat label="Holdout Δ vs baseline" value={sel?.holdout && baseline?.holdout ? bps(sel.holdout.returnBps - baseline.holdout.returnBps, { sign: true }) : "—"} sub="net return, same data and costs" tone={sel?.holdout && baseline?.holdout ? (sel.holdout.returnBps > baseline.holdout.returnBps ? "pos" : sel.holdout.returnBps < baseline.holdout.returnBps ? "neg" : "flat") : undefined} />
            </div>

            <Panel title="Windows">
              <div className="flex h-8 overflow-hidden rounded-lg text-[11px]">
                {r.windows.map(([name, a, b]) => {
                  const total = r.windows[r.windows.length - 1]![2] - r.windows[0]![1];
                  return (
                    <div key={name} style={{ width: `${((b - a) / total) * 100}%` }} className={cn("flex flex-col justify-center px-2", name === "train" ? "bg-accent/25 text-accent" : name === "validation" ? "bg-accent/12 text-fg-muted" : "bg-warning-soft text-warning")}>
                      <span className="font-medium capitalize">{name}</span>
                    </div>
                  );
                })}
              </div>
              <div className="mt-2 grid gap-1 text-[12px] text-fg-muted sm:grid-cols-3">
                {r.windows.map(([name, a, b]) => (
                  <span key={name} className="tabular">
                    <span className="capitalize">{name}</span>: {utcTime(a)} → {utcTime(b)} UTC ({duration(b - a)})
                  </span>
                ))}
              </div>
            </Panel>

            <div className="space-y-2" role="note">
              {r.warnings.map((w, i) => (
                <p key={i} className="flex items-start gap-2 rounded-lg border border-warning/25 bg-warning-soft px-3 py-2 text-[12.5px] text-warning">
                  <AlertTriangle className="mt-0.5 size-3.5 shrink-0" aria-hidden /> {w}
                </p>
              ))}
            </div>

            <Panel title="Held-out comparison" description="Opened once after selection. Same universe, costs, capital and data coverage for both.">
              <div className="grid gap-3 md:grid-cols-2">
                <HoldoutCard title="Baseline (unchanged)" c={baseline} tone="base" />
                <HoldoutCard title={sel?.isBaseline ? "Selected (baseline kept)" : "Selected candidate"} c={sel} tone="sel" />
              </div>
            </Panel>

            <Panel title="Candidates" description="Ranked by validation score. Selection used train + validation only." bodyClassName="p-0">
              <Table>
                <thead>
                  <tr>
                    <th className={th} rowSpan={2}>
                      Candidate
                    </th>
                    <th className={th} rowSpan={2}>
                      Changes
                    </th>
                    <th className={cn(th, "border-l text-center")} colSpan={4}>
                      Train
                    </th>
                    <th className={cn(th, "border-l text-center")} colSpan={4}>
                      Validation
                    </th>
                    <th className={cn(th, "border-l")} rowSpan={2}>
                      <span className="sr-only">Actions</span>
                    </th>
                  </tr>
                  <tr>
                    {["Return", "Max DD", "Trades", "Score", "Return", "Max DD", "Trades", "Score"].map((h, i) => (
                      <th key={i} className={cn(th, "text-right", i % 4 === 0 && "border-l")}>
                        {h}
                      </th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {winners.map((c) => {
                    const isSel = c.id === r.selectedId;
                    return (
                      <tr key={c.id} className={cn(isSel && "bg-accent-soft/40")}>
                        <td className={td}>
                          <span className="inline-flex items-center gap-1.5">
                            {isSel && <Trophy className="size-3.5 text-accent" aria-label="Selected" />}
                            <Mono className={cn(isSel && "text-fg")}>{c.id}</Mono>
                            {c.isBaseline && <Badge>baseline</Badge>}
                          </span>
                        </td>
                        <td className={cn(td, "font-sans text-[12px]")}>
                          {c.assignments.length === 0 ? (
                            <span className="text-fg-subtle">— no change —</span>
                          ) : (
                            <span className="flex flex-col gap-0.5">
                              {c.assignments.map(([p, v]) => (
                                <span key={p}>
                                  <span className="text-fg-muted">{pathLabel(p, base)}</span> = <span className="tabular text-fg">{displayValue(p, v, base)}</span>
                                </span>
                              ))}
                            </span>
                          )}
                        </td>
                        <WindowCells w={c.train} />
                        <WindowCells w={c.validation} highlight />
                        <td className={td}>
                          {c.isBaseline ? null : saved[c.id] ? (
                            <Link href={`/strategies/${sum.strategyId}`} className="inline-flex items-center gap-1 text-[12px] text-positive hover:underline">
                              <Check className="size-3.5" aria-hidden /> saved as v{saved[c.id]}
                            </Link>
                          ) : (
                            <Button size="sm" variant={isSel ? "primary" : "ghost"} onClick={() => setSaveFor(c)} aria-label={`Save ${c.id} as a new draft version`}>
                              <GitBranchPlus className="size-4" aria-hidden /> {isSel ? "Save as version" : "Save"}
                            </Button>
                          )}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </Table>
            </Panel>
            <p className="flex items-center gap-1.5 text-[12px] text-fg-subtle">
              <Lock className="size-3" aria-hidden /> No experiment can change a saved, running or deployed strategy. Saving a candidate creates a new immutable version that must go through its own backtest, paper and review cycle.
            </p>
          </>
        )}
      </PageBody>

      <Dialog open={!!saveFor} onClose={() => setSaveFor(null)} title={`Save ${saveFor?.id ?? ""} as a new version?`}>
        <div className="space-y-3 text-[13px] text-fg-muted">
          <p>
            This creates a new immutable version of <strong className="text-fg">{sum.strategyName}</strong> with the candidate&apos;s parameters. Nothing is deployed and no session changes.
          </p>
          {saveFor && (
            <ul className="space-y-0.5 rounded-lg border border-line bg-bg/50 p-3 text-[12.5px]">
              {saveFor.assignments.map(([p, v]) => (
                <li key={p}>
                  {pathLabel(p, base)} → <span className="tabular text-fg">{displayValue(p, v, base)}</span>
                </li>
              ))}
            </ul>
          )}
          <label className="block">
            <span className="mb-1 block text-[12px]">Version note</span>
            <input value={note} onChange={(e) => setNote(e.target.value)} maxLength={500} placeholder={`From experiment ${id}`} className="h-9 w-full rounded-lg border border-line-strong bg-bg/60 px-3 text-[13px] text-fg focus:border-accent/60 focus:outline-none" />
          </label>
          {saveErr && <p className="text-negative">{saveErr.code === "no_semantic_change" ? "An identical version already exists for this strategy." : saveErr.message}</p>}
        </div>
        <div className="mt-5 flex justify-end gap-2">
          <Button variant="ghost" size="sm" onClick={() => setSaveFor(null)}>
            Cancel
          </Button>
          <Button size="sm" onClick={save} disabled={saving}>
            <GitBranchPlus className="size-4" aria-hidden /> {saving ? "Saving…" : "Save new version"}
          </Button>
        </div>
      </Dialog>
    </>
  );
}
