"use client";
import { useCallback, useEffect, useMemo, useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { FlaskConical, Lock, SlidersHorizontal } from "lucide-react";
import { api, ApiError } from "@/lib/api";
import { useApi } from "@/lib/hooks";
import { PageHeader, PageBody, SyntheticNotice, Panel, Field, inputClass, Segmented } from "@/components/app/Page";
import { ErrorState, EmptyState, Skeleton } from "@/components/app/States";
import { Badge, Button } from "@/components/ui";
import { SessionStatusBadge, StrategyVersionPicker } from "@/components/ops/common";
import { paramDefs, parseValues, unitLabel, type ParamDef } from "@/components/ops/params";
import { ago, pct, shortHash } from "@/lib/format";
import { cn } from "@/lib/cn";
import type { ExperimentSummary, JobView, MetaResponse, StrategyVersion } from "@/lib/types-ops";

const MAX_CANDIDATES = 24;

function ParamRow({ def, enabled, text, onToggle, onText }: { def: ParamDef; enabled: boolean; text: string; onToggle: (v: boolean) => void; onText: (t: string) => void }) {
  const id = `p-${def.path.replace(/\W/g, "-")}`;
  const parsed = enabled ? parseValues(def, text) : null;
  const err = parsed && "error" in parsed ? parsed.error : null;
  return (
    <div className={cn("rounded-lg border p-3 transition-colors", enabled ? "border-accent/30 bg-accent-soft/30" : "border-line")}>
      <div className="flex items-start gap-3">
        <input id={`${id}-on`} type="checkbox" checked={enabled} onChange={(e) => onToggle(e.target.checked)} className="mt-1 size-4 accent-[var(--color-accent)]" />
        <div className="min-w-0 flex-1">
          <label htmlFor={`${id}-on`} className="block text-[13px] font-medium text-fg">
            {def.label}
          </label>
          <div className="mt-0.5 font-mono text-[10.5px] text-fg-subtle">
            {def.path} · current {def.current}
            {unitLabel[def.unit] && ` ${unitLabel[def.unit]}`}
          </div>
          {enabled && (
            <div className="mt-2">
              <label htmlFor={id} className="sr-only">
                Values for {def.label} in {unitLabel[def.unit] || "units"}
              </label>
              <div className="flex items-center gap-2">
                <input id={id} value={text} onChange={(e) => onText(e.target.value)} className={cn(inputClass, "font-mono", err && "border-negative/60")} placeholder={def.suggest} aria-invalid={!!err} />
                {unitLabel[def.unit] && <span className="w-10 shrink-0 text-[12px] text-fg-muted">{unitLabel[def.unit]}</span>}
              </div>
              {err ? <p className="mt-1 text-[11.5px] text-negative">{err}</p> : <p className="mt-1 text-[11.5px] text-fg-subtle">{"values" in (parsed ?? {}) ? `${(parsed as { values: unknown[] }).values.length} value(s), comma-separated` : ""}</p>}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

export default function OptimizePage() {
  const router = useRouter();
  const [strategyId, setStrategyId] = useState("");
  const [version, setVersion] = useState<number | null>(null);
  const [detail, setDetail] = useState<StrategyVersion | null>(null);
  const [on, setOn] = useState<Record<string, boolean>>({});
  const [texts, setTexts] = useState<Record<string, string>>({});
  const [objective, setObjective] = useState("return_over_drawdown");
  const [train, setTrain] = useState(50);
  const [validation, setValidation] = useState(25);
  const [capital, setCapital] = useState("10");
  const [cost, setCost] = useState("fixture-cost-v1");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<ApiError | Error | null>(null);
  const meta = useApi<MetaResponse>("/meta");
  const list = useApi<{ experiments: JobView<null, ExperimentSummary>[] }>("/experiments", { pollMs: 3000 });

  const onPick = useCallback((s: string, v: number | null, d: StrategyVersion | null) => {
    setStrategyId(s);
    setVersion(v);
    setDetail(d);
  }, []);
  const detailHash = detail?.hash;
  useEffect(() => {
    setOn({});
    setTexts({});
  }, [detailHash]);

  const defs = useMemo(() => paramDefs(detail), [detail]);
  const chosen = defs.filter((d) => on[d.path]);
  const parsed = chosen.map((d) => ({ d, r: parseValues(d, texts[d.path] ?? d.suggest) }));
  const parseErr = parsed.find((p) => "error" in p.r);
  const combos = parsed.reduce((n, p) => n * ("values" in p.r ? p.r.values.length : 1), chosen.length ? 1 : 0);
  const holdout = 100 - train - validation;
  const splitErr = train < 20 ? "Train must be at least 20%." : validation < 10 ? "Validation must be at least 10%." : holdout < 5 ? "Leave at least 5% for the holdout." : null;

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    if (!detail || version === null) return;
    setBusy(true);
    setErr(null);
    try {
      const params = parsed.map((p) => ({ path: p.d.path, values: "values" in p.r ? p.r.values : [] }));
      const r = await api<{ id: string }>("/experiments", { body: { strategyId, version, params, objective, trainBps: train * 100, validationBps: validation * 100, capitalSol: capital, costProfileId: cost } });
      router.push(`/optimize/${r.id}`);
    } catch (e) {
      setErr(e as ApiError);
      setBusy(false);
    }
  }

  const experiments = list.data?.experiments ?? [];

  return (
    <>
      <PageHeader
        eyebrow="Optimization Lab"
        title="Parameter experiments"
        description="Try a bounded set of explicit parameter variations. Candidates are scored on the training and validation windows only; the holdout is opened once, for the selected candidate and the baseline. Risk limits and sizing stay fixed."
        actions={<Badge variant="demo">Synthetic</Badge>}
      />
      <PageBody>
        <SyntheticNotice>Experiment results come from synthetic fixture replays. A better in-sample score is not evidence of future performance — and selecting the best of many candidates biases that score upward.</SyntheticNotice>
        <div className="grid gap-6 xl:grid-cols-[minmax(0,560px)_minmax(0,1fr)]">
          <Panel title="New experiment">
            <form onSubmit={submit} className="space-y-5">
              <StrategyVersionPicker strategyId={strategyId} version={version} onChange={onPick} idPrefix="opt" />

              <fieldset className="space-y-2">
                <legend className="mb-1 text-[12px] font-medium text-fg-muted">What may change</legend>
                {detail && defs.length === 0 && <p className="text-[12.5px] text-fg-subtle">This version has no optimizable literal parameters.</p>}
                {!detail && <Skeleton className="h-16 w-full" />}
                {defs.map((d) => (
                  <ParamRow
                    key={d.path}
                    def={d}
                    enabled={!!on[d.path]}
                    text={texts[d.path] ?? d.suggest}
                    onToggle={(v) => setOn({ ...on, [d.path]: v })}
                    onText={(t) => setTexts({ ...texts, [d.path]: t })}
                  />
                ))}
                <p className="flex items-center gap-1.5 pt-1 text-[11.5px] text-fg-subtle">
                  <Lock className="size-3" aria-hidden /> Position sizing, risk limits, slippage and data-age limits are fixed and cannot be optimized.
                </p>
              </fieldset>

              <div className="grid gap-3 sm:grid-cols-2">
                <Field label="Objective" htmlFor="opt-objective" hint={objective === "net_return" ? "Net return on the window." : "Net return ÷ max drawdown (min 1%). Penalises fragile peaks."}>
                  <select id="opt-objective" className={inputClass} value={objective} onChange={(e) => setObjective(e.target.value)}>
                    <option value="return_over_drawdown">Return / drawdown</option>
                    <option value="net_return">Net return</option>
                  </select>
                </Field>
                <Field label="Cost profile" htmlFor="opt-cost">
                  <select id="opt-cost" className={inputClass} value={cost} onChange={(e) => setCost(e.target.value)}>
                    {(meta.data?.costProfiles ?? [{ id: "fixture-cost-v1", label: "Base" }]).map((c) => (
                      <option key={c.id} value={c.id}>
                        {c.label} ({c.id})
                      </option>
                    ))}
                  </select>
                </Field>
                <Field label="Train window (%)" htmlFor="opt-train">
                  <input id="opt-train" type="number" min={20} max={85} className={inputClass} value={train} onChange={(e) => setTrain(Number(e.target.value))} />
                </Field>
                <Field label="Validation window (%)" htmlFor="opt-val">
                  <input id="opt-val" type="number" min={10} max={70} className={inputClass} value={validation} onChange={(e) => setValidation(Number(e.target.value))} />
                </Field>
                <Field label="Virtual capital (SOL)" htmlFor="opt-cap">
                  <input id="opt-cap" className={inputClass} inputMode="decimal" value={capital} onChange={(e) => setCapital(e.target.value)} />
                </Field>
              </div>

              {/* Split preview */}
              <div>
                <div className="mb-1.5 text-[12px] font-medium text-fg-muted">Chronological split (after warm-up)</div>
                <div className="flex h-7 overflow-hidden rounded-lg text-[11px] font-medium" aria-label={`Train ${train}%, validation ${validation}%, holdout ${holdout}%`} role="img">
                  <div className="grid place-items-center bg-accent/25 text-accent" style={{ width: `${Math.max(0, train)}%` }}>
                    Train {train}%
                  </div>
                  <div className="grid place-items-center bg-accent/12 text-fg-muted" style={{ width: `${Math.max(0, validation)}%` }}>
                    Validation {validation}%
                  </div>
                  <div className="grid place-items-center bg-warning-soft text-warning" style={{ width: `${Math.max(0, holdout)}%` }}>
                    {holdout >= 8 ? `Holdout ${holdout}%` : `${holdout}%`}
                  </div>
                </div>
                {splitErr && <p className="mt-1 text-[11.5px] text-negative">{splitErr}</p>}
              </div>

              <div className="flex flex-wrap items-center justify-between gap-3 border-t border-line pt-4">
                <p className={cn("text-[12.5px]", combos > MAX_CANDIDATES ? "text-negative" : "text-fg-muted")} aria-live="polite">
                  <span className="tabular font-semibold">{combos}</span> candidate{combos === 1 ? "" : "s"} + baseline · budget {MAX_CANDIDATES}
                </p>
                <Button type="submit" disabled={busy || !chosen.length || !!parseErr || !!splitErr || combos > MAX_CANDIDATES || version === null} data-testid="run-experiment">
                  <FlaskConical className="size-4" aria-hidden /> {busy ? "Starting…" : "Run experiment"}
                </Button>
              </div>
              {parseErr && "error" in parseErr.r && <p className="text-[12px] text-negative">{parseErr.r.error}</p>}
              <ErrorState error={err} />
            </form>
          </Panel>

          <section aria-labelledby="exp-h" className="min-w-0 space-y-3">
            <h2 id="exp-h" className="text-[13px] font-semibold">
              Experiments
            </h2>
            <ErrorState error={list.error} retry={list.reload} />
            {list.loading && !list.data ? (
              <Skeleton className="h-24 w-full" />
            ) : experiments.length === 0 ? (
              <EmptyState icon={<SlidersHorizontal className="size-5" aria-hidden />} title="No experiments yet" body="Pick a strategy version, choose one or two parameters to vary and run a bounded experiment." />
            ) : (
              <ul className="space-y-2">
                {experiments.map((x) => (
                  <li key={x.id}>
                    <Link href={`/optimize/${x.id}`} className="block rounded-xl border border-line bg-surface/60 p-4 hover:border-line-strong focus-visible:outline-2 focus-visible:outline-accent">
                      <div className="flex items-start justify-between gap-3">
                        <div className="min-w-0">
                          <div className="truncate font-medium">
                            {x.summary.strategyName} <span className="text-fg-muted">v{x.summary.version}</span>
                          </div>
                          <div className="mt-0.5 font-mono text-[11px] text-fg-subtle">
                            {x.id} · {shortHash(x.summary.hash)} · {ago(x.createdMs)}
                          </div>
                        </div>
                        {x.status === "running" ? <Badge variant="accent">running {pct(x.progress, 0)}</Badge> : x.status === "failed" ? <Badge variant="negative">failed</Badge> : <SessionStatusBadge status={x.status} />}
                      </div>
                      <div className="mt-2 flex flex-wrap gap-1.5">
                        {x.summary.params.map((p) => (
                          <Badge key={p.path} className="font-mono">
                            {p.path} ×{p.values.length}
                          </Badge>
                        ))}
                        {x.summary.candidates !== undefined && <Badge variant="neutral">{x.summary.candidates} candidates</Badge>}
                      </div>
                      {x.error && <p className="mt-2 text-[12px] text-negative">{x.error}</p>}
                    </Link>
                  </li>
                ))}
              </ul>
            )}
          </section>
        </div>
      </PageBody>
    </>
  );
}
