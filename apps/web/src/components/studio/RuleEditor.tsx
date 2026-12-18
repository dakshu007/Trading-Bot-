"use client";
import { useEffect, useId, useState } from "react";
import { ArrowDown, ArrowUp, CheckCircle2, CircleHelp, Plus, Trash2, XCircle } from "lucide-react";
import type { CostProfile, ExprDoc, Issue, OperandDoc, StrategyDoc, ValidationReport } from "@/lib/types-studio";
import { inputClass, Segmented } from "@/components/app/Page";
import { Badge } from "@/components/ui";
import { cn } from "@/lib/cn";
import {
  atomicToSol,
  clone,
  CMP_OPS,
  CONDITION_PRESETS,
  entryList,
  entryRuleId,
  FEATURE_LABELS,
  featureParamsLabel,
  inputToLiteral,
  INTERVAL_OPTIONS,
  isComparison,
  isLiteral,
  literalToInput,
  literalUnit,
  setEntryList,
  solToAtomic,
  WINDOW_OPTIONS,
  WINDOWED,
} from "./docEdit";

/** Text input that keeps a local string, commits parsed values, and flags invalid input without discarding it. */
function UnitInput({
  value,
  onCommit,
  unit,
  label,
  className,
  placeholder,
  disabled,
}: {
  value: string;
  onCommit: (s: string) => boolean;
  unit?: string;
  label: string;
  className?: string;
  placeholder?: string;
  disabled?: boolean;
}) {
  const [local, setLocal] = useState(value);
  const [focused, setFocused] = useState(false);
  const [bad, setBad] = useState(false);
  useEffect(() => {
    if (!focused) {
      setLocal(value);
      setBad(false);
    }
  }, [value, focused]);
  return (
    <div className={cn("relative", className)}>
      <input
        aria-label={label}
        aria-invalid={bad || undefined}
        inputMode="decimal"
        value={local}
        disabled={disabled}
        placeholder={placeholder}
        onFocus={() => setFocused(true)}
        onBlur={() => setFocused(false)}
        onChange={(e) => {
          setLocal(e.target.value);
          setBad(!onCommit(e.target.value));
        }}
        className={cn(inputClass, "tabular h-8 pr-12", bad && "border-negative/70 focus:border-negative focus:ring-negative/20")}
      />
      {unit && <span className="pointer-events-none absolute right-2.5 top-1/2 -translate-y-1/2 text-[11px] text-fg-subtle">{unit}</span>}
    </div>
  );
}

const selectClass = cn(inputClass, "h-8 w-auto pr-7 text-[12.5px]");

function ruleState(id: string, validation: ValidationReport | null) {
  return validation?.rules.find((r) => r.id === id) ?? null;
}

function issuesFor(path: string, list: Issue[] | undefined) {
  return (list ?? []).filter((i) => i.path === path || i.path.startsWith(path + ".") || i.path.startsWith(path + "["));
}

function OperandFeature({ o, onChange, side }: { o: OperandDoc; onChange: (o: OperandDoc) => void; side: string }) {
  const name = o.feature ?? "";
  return (
    <div className="flex flex-wrap items-center gap-1.5">
      <span className="rounded-md bg-white/[0.05] px-2 py-1 text-[12.5px] font-medium text-fg">{FEATURE_LABELS[name] ?? name}</span>
      {WINDOWED.has(name) && (
        <select aria-label={`${side} window`} className={selectClass} value={o.windowMs ?? 60_000} onChange={(e) => onChange({ ...o, windowMs: Number(e.target.value) })}>
          {WINDOW_OPTIONS.map((w) => (
            <option key={w.ms} value={w.ms}>
              over {w.label}
            </option>
          ))}
          {!WINDOW_OPTIONS.some((w) => w.ms === o.windowMs) && o.windowMs && <option value={o.windowMs}>{o.windowMs / 1000}s</option>}
        </select>
      )}
      {o.intervalMs !== undefined && (
        <select aria-label={`${side} candle interval`} className={selectClass} value={o.intervalMs} onChange={(e) => onChange({ ...o, intervalMs: Number(e.target.value) })}>
          {INTERVAL_OPTIONS.map((w) => (
            <option key={w.ms} value={w.ms}>
              {w.label}
            </option>
          ))}
        </select>
      )}
      {o.period !== undefined && (
        <UnitInput
          label={`${side} period`}
          className="w-24"
          unit="period"
          value={String(o.period)}
          onCommit={(s) => {
            const n = Number(s);
            if (!Number.isInteger(n) || n < 2 || n > 500) return false;
            onChange({ ...o, period: n });
            return true;
          }}
        />
      )}
      {o.fast !== undefined && <span className="text-[11.5px] text-fg-subtle">{featureParamsLabel(o)}</span>}
    </div>
  );
}

function ConditionCard({
  expr,
  index,
  count,
  ruleId,
  validation,
  onChange,
  onRemove,
  onMove,
}: {
  expr: ExprDoc;
  index: number;
  count: number;
  ruleId: string;
  validation: ValidationReport | null;
  onChange: (e: ExprDoc) => void;
  onRemove: () => void;
  onMove: (dir: -1 | 1) => void;
}) {
  const rule = ruleState(ruleId, validation);
  const nested = validation?.rules.filter((r) => r.id.startsWith(ruleId + ".")) ?? [];
  const errs = issuesFor(ruleId, validation?.errors);
  const cmp = isComparison(expr);
  const crossing = expr.op.startsWith("crosses");
  return (
    <li className="group rounded-lg border border-line bg-bg/40 p-3 transition-colors hover:border-line-strong">
      <div className="flex items-start gap-2">
        <span className="mt-0.5 grid size-5 shrink-0 place-items-center rounded-md bg-accent-soft font-mono text-[10.5px] text-accent">{index + 1}</span>
        <p className="min-w-0 flex-1 text-[13px] leading-snug text-fg">{rule?.description ?? (nested.length ? `${expr.op.toUpperCase()} group` : "Condition")}</p>
        <div className="flex shrink-0 items-center gap-0.5 opacity-70 group-hover:opacity-100 group-focus-within:opacity-100">
          <button type="button" aria-label={`Move condition ${index + 1} up`} disabled={index === 0} onClick={() => onMove(-1)} className="rounded p-1 text-fg-muted hover:bg-white/5 hover:text-fg disabled:opacity-30">
            <ArrowUp className="size-3.5" />
          </button>
          <button type="button" aria-label={`Move condition ${index + 1} down`} disabled={index === count - 1} onClick={() => onMove(1)} className="rounded p-1 text-fg-muted hover:bg-white/5 hover:text-fg disabled:opacity-30">
            <ArrowDown className="size-3.5" />
          </button>
          <button type="button" aria-label={`Remove condition ${index + 1}`} disabled={count <= 1} onClick={onRemove} className="rounded p-1 text-fg-muted hover:bg-negative-soft hover:text-negative disabled:opacity-30">
            <Trash2 className="size-3.5" />
          </button>
        </div>
      </div>
      {cmp && expr.left?.feature && (
        <div className="mt-2.5 flex flex-wrap items-center gap-1.5 pl-7">
          <OperandFeature o={expr.left} side="Left" onChange={(left) => onChange({ ...expr, left })} />
          {crossing ? (
            <span className="rounded-md bg-warning-soft px-2 py-1 text-[11.5px] font-medium text-warning">{expr.op === "crosses_above" ? "crosses above" : "crosses below"}</span>
          ) : (
            <select aria-label="Comparison" className={cn(selectClass, "font-mono")} value={expr.op} onChange={(e) => onChange({ ...expr, op: e.target.value })}>
              {CMP_OPS.map((o) => (
                <option key={o.op} value={o.op}>
                  {o.label}
                </option>
              ))}
              {!CMP_OPS.some((o) => o.op === expr.op) && <option value={expr.op}>{expr.op}</option>}
            </select>
          )}
          {isLiteral(expr.right) ? (
            <UnitInput
              label={`Threshold for condition ${index + 1}`}
              className="w-36"
              unit={literalUnit(expr.right!.type)}
              value={literalToInput(expr.right!)}
              onCommit={(s) => {
                const v = inputToLiteral(expr.right!.type, s);
                if (v === null) return false;
                onChange({ ...expr, right: { ...expr.right!, value: v } });
                return true;
              }}
            />
          ) : expr.right?.feature ? (
            <OperandFeature o={expr.right} side="Right" onChange={(right) => onChange({ ...expr, right })} />
          ) : null}
        </div>
      )}
      {nested.length > 0 && (
        <ul className="mt-2 space-y-1 border-l border-line pl-3 ml-7 text-[12px] text-fg-muted">
          {nested.map((r) => (
            <li key={r.id}>{r.description}</li>
          ))}
          <li className="text-fg-subtle">Nested groups are shown read-only; ask the assistant or edit a flat list to change them.</li>
        </ul>
      )}
      {errs.map((e, i) => (
        <p key={i} className="mt-2 pl-7 text-[12px] text-negative">
          {e.message}
        </p>
      ))}
    </li>
  );
}

function OptionalPct({ label, value, onChange, help, path, validation }: { label: string; value: number | undefined; onChange: (v: number | undefined) => void; help: string; path: string; validation: ValidationReport | null }) {
  const id = useId();
  const on = value !== undefined;
  const errs = issuesFor(path, validation?.errors);
  return (
    <div className="space-y-1">
      <div className="flex items-center justify-between gap-2">
        <label htmlFor={id} className="flex items-center gap-2 text-[12.5px] text-fg">
          <input id={id} type="checkbox" checked={on} onChange={(e) => onChange(e.target.checked ? 1000 : undefined)} className="size-3.5 accent-[var(--color-accent)]" />
          {label}
        </label>
        <UnitInput
          label={label}
          className="w-28"
          unit="%"
          disabled={!on}
          value={on ? String(value! / 100) : ""}
          placeholder="off"
          onCommit={(s) => {
            const n = Number(s);
            if (!Number.isFinite(n) || n <= 0 || n > 100) return false;
            onChange(Math.round(n * 100));
            return true;
          }}
        />
      </div>
      <p className="text-[11px] text-fg-subtle">{help}</p>
      {errs.map((e, i) => (
        <p key={i} className="text-[11.5px] text-negative">
          {e.message}
        </p>
      ))}
    </div>
  );
}

function Section({ title, children, aside }: { title: string; children: React.ReactNode; aside?: React.ReactNode }) {
  return (
    <section className="space-y-2.5">
      <div className="flex items-center justify-between gap-2">
        <h3 className="text-[11px] font-semibold uppercase tracking-[0.12em] text-fg-subtle">{title}</h3>
        {aside}
      </div>
      {children}
    </section>
  );
}

function Row({ label, children, hint }: { label: string; children: React.ReactNode; hint?: string }) {
  return (
    <div className="flex items-center justify-between gap-3" title={hint}>
      <span className="text-[12.5px] text-fg-muted">{label}</span>
      {children}
    </div>
  );
}

export function RuleEditor({ doc, validation, onChange, costProfiles }: { doc: StrategyDoc; validation: ValidationReport | null; onChange: (d: StrategyDoc) => void; costProfiles: CostProfile[] }) {
  const { op, children, wrapped } = entryList(doc);
  const [adding, setAdding] = useState(false);
  const exitRules = validation?.rules.filter((r) => r.group === "exit") ?? [];

  const setChildren = (next: ExprDoc[], nextOp = op) => onChange(setEntryList(doc, nextOp, next));
  const patch = (f: (d: StrategyDoc) => void) => {
    const d = clone(doc);
    f(d);
    onChange(d);
  };

  return (
    <div className="space-y-6">
      <Section title="Name">
        <input aria-label="Strategy name" value={doc.name} maxLength={120} onChange={(e) => patch((d) => (d.name = e.target.value))} className={cn(inputClass, "h-9 font-medium")} />
      </Section>

      <Section
        title="Entry conditions"
        aside={
          <Segmented
            label="Combine entry conditions"
            value={op}
            options={[
              { value: "all", label: "ALL (AND)" },
              { value: "any", label: "ANY (OR)" },
            ]}
            onChange={(v) => setChildren(children, v)}
          />
        }
      >
        <p className="text-[11.5px] leading-relaxed text-fg-subtle">
          {op === "all" ? "Enters only when every condition is true." : "Enters when at least one condition is true."} Missing or warming-up data counts as <em>unknown</em>, never as a pass.
        </p>
        <ol className="space-y-2" aria-label="Entry conditions">
          {children.map((c, i) => (
            <ConditionCard
              key={i}
              expr={c}
              index={i}
              count={children.length}
              ruleId={entryRuleId(i, wrapped)}
              validation={validation}
              onChange={(e) => setChildren(children.map((x, j) => (j === i ? e : x)))}
              onRemove={() => setChildren(children.filter((_, j) => j !== i))}
              onMove={(dir) => {
                const next = [...children];
                const [it] = next.splice(i, 1);
                next.splice(i + dir, 0, it!);
                setChildren(next);
              }}
            />
          ))}
        </ol>
        {adding ? (
          <div className="rounded-lg border border-accent/30 bg-accent-soft/30 p-2">
            <div className="mb-1.5 flex items-center justify-between px-1">
              <span className="text-[12px] font-medium text-fg">Add a condition</span>
              <button type="button" onClick={() => setAdding(false)} className="text-[12px] text-fg-muted hover:text-fg">
                Cancel
              </button>
            </div>
            <ul className="grid gap-1 sm:grid-cols-2">
              {CONDITION_PRESETS.map((p) => (
                <li key={p.id}>
                  <button
                    type="button"
                    disabled={children.length >= 16}
                    onClick={() => {
                      setChildren([...children, clone(p.expr)]);
                      setAdding(false);
                    }}
                    className="w-full rounded-md px-2 py-1.5 text-left hover:bg-white/[0.05] focus-visible:outline-2 focus-visible:outline-accent"
                  >
                    <span className="block text-[12.5px] font-medium text-fg">{p.label}</span>
                    <span className="block text-[11.5px] text-fg-muted">{p.hint}</span>
                  </button>
                </li>
              ))}
            </ul>
          </div>
        ) : (
          <button type="button" onClick={() => setAdding(true)} className="flex h-8 w-full items-center justify-center gap-1.5 rounded-lg border border-dashed border-line-strong text-[12.5px] text-fg-muted hover:border-accent/50 hover:text-fg">
            <Plus className="size-3.5" aria-hidden /> Add condition
          </button>
        )}
      </Section>

      <Section title="Exits">
        <div className="space-y-3 rounded-lg border border-line bg-bg/40 p-3">
          <OptionalPct label="Stop loss" path="exits.stopLossBps" validation={validation} value={doc.exits.stopLossBps} onChange={(v) => patch((d) => (d.exits.stopLossBps = v))} help="A trigger, not a guaranteed fill price. Illiquid markets can gap past it." />
          <OptionalPct label="Take profit" path="exits.takeProfitBps" validation={validation} value={doc.exits.takeProfitBps} onChange={(v) => patch((d) => (d.exits.takeProfitBps = v))} help="Exit attempt when the position is up by this much." />
          <OptionalPct label="Trailing stop" path="exits.trailingStopBps" validation={validation} value={doc.exits.trailingStopBps} onChange={(v) => patch((d) => (d.exits.trailingStopBps = v))} help="Exit when price falls this far from its peak since entry." />
          <div className="space-y-1">
            <div className="flex items-center justify-between gap-2">
              <label className="flex items-center gap-2 text-[12.5px] text-fg">
                <input type="checkbox" checked={doc.exits.maxHoldMs !== undefined} onChange={(e) => patch((d) => (d.exits.maxHoldMs = e.target.checked ? 1_800_000 : undefined))} className="size-3.5 accent-[var(--color-accent)]" />
                Time exit
              </label>
              <UnitInput
                label="Maximum holding time"
                className="w-28"
                unit="min"
                disabled={doc.exits.maxHoldMs === undefined}
                placeholder="off"
                value={doc.exits.maxHoldMs !== undefined ? String(doc.exits.maxHoldMs / 60_000) : ""}
                onCommit={(s) => {
                  const n = Number(s);
                  if (!Number.isFinite(n) || n <= 0 || n > 7 * 24 * 60) return false;
                  patch((d) => (d.exits.maxHoldMs = Math.round(n * 60_000)));
                  return true;
                }}
              />
            </div>
            <p className="text-[11px] text-fg-subtle">Close any position held longer than this.</p>
          </div>
          {exitRules.length > 0 && (
            <div className="border-t border-line pt-2">
              <p className="text-[11.5px] font-medium text-fg-muted">Exit rule (from assistant, read-only)</p>
              <ul className="mt-1 space-y-0.5 text-[12px] text-fg">
                {exitRules.map((r) => (
                  <li key={r.id}>{r.description}</li>
                ))}
              </ul>
            </div>
          )}
          {issuesFor("exits", validation?.errors)
            .filter((e) => e.path === "exits")
            .map((e, i) => (
              <p key={i} className="text-[12px] text-negative">
                {e.message}
              </p>
            ))}
        </div>
      </Section>

      <Section
        title="Position sizing"
        aside={
          <Segmented
            label="Sizing mode"
            value={doc.sizing.kind}
            options={[
              { value: "fixed_quote", label: "Fixed" },
              { value: "budget_bps", label: "% of budget" },
            ]}
            onChange={(k) =>
              patch((d) => {
                d.sizing = k === "fixed_quote" ? { kind: "fixed_quote", amountAtomic: "1000000000" } : { kind: "budget_bps", bps: 1000, maxAtomic: "2000000000" };
              })
            }
          />
        }
      >
        <div className="space-y-2 rounded-lg border border-line bg-bg/40 p-3">
          {doc.sizing.kind === "fixed_quote" ? (
            <Row label="Amount per entry (virtual)">
              <UnitInput
                label="Amount per entry"
                className="w-36"
                unit="SOL"
                value={atomicToSol(doc.sizing.amountAtomic)}
                onCommit={(s) => {
                  const a = solToAtomic(s);
                  if (!a || a === "0") return false;
                  patch((d) => (d.sizing = { kind: "fixed_quote", amountAtomic: a }));
                  return true;
                }}
              />
            </Row>
          ) : (
            <>
              <Row label="Share of available budget">
                <UnitInput
                  label="Share of available budget"
                  className="w-28"
                  unit="%"
                  value={String(doc.sizing.bps / 100)}
                  onCommit={(s) => {
                    const n = Number(s);
                    if (!Number.isFinite(n) || n <= 0 || n > 100) return false;
                    patch((d) => {
                      if (d.sizing.kind === "budget_bps") d.sizing.bps = Math.round(n * 100);
                    });
                    return true;
                  }}
                />
              </Row>
              <Row label="Capped at">
                <UnitInput
                  label="Maximum per entry"
                  className="w-36"
                  unit="SOL"
                  value={atomicToSol(doc.sizing.maxAtomic)}
                  onCommit={(s) => {
                    const a = solToAtomic(s);
                    if (!a || a === "0") return false;
                    patch((d) => {
                      if (d.sizing.kind === "budget_bps") d.sizing.maxAtomic = a;
                    });
                    return true;
                  }}
                />
              </Row>
            </>
          )}
          {issuesFor("sizing", validation?.errors).map((e, i) => (
            <p key={i} className="text-[12px] text-negative">
              {e.message}
            </p>
          ))}
        </div>
      </Section>

      <Section title="Risk limits">
        <div className="space-y-2 rounded-lg border border-line bg-bg/40 p-3">
          <Row label="Max open positions">
            <UnitInput
              label="Max open positions"
              className="w-28"
              unit="pos."
              value={String(doc.limits.maxOpenPositions)}
              onCommit={(s) => {
                const n = Number(s);
                if (!Number.isInteger(n) || n < 1 || n > 50) return false;
                patch((d) => (d.limits.maxOpenPositions = n));
                return true;
              }}
            />
          </Row>
          <Row label="Max order size">
            <UnitInput
              label="Max order size"
              className="w-36"
              unit="SOL"
              value={atomicToSol(doc.limits.maxOrderQuoteAtomic)}
              onCommit={(s) => {
                const a = solToAtomic(s);
                if (!a || a === "0") return false;
                patch((d) => (d.limits.maxOrderQuoteAtomic = a));
                return true;
              }}
            />
          </Row>
          <Row label="Slippage tolerance">
            <UnitInput
              label="Slippage tolerance"
              className="w-28"
              unit="%"
              value={String(doc.limits.maxSlippageBps / 100)}
              onCommit={(s) => {
                const n = Number(s);
                if (!Number.isFinite(n) || n <= 0 || n > 50) return false;
                patch((d) => (d.limits.maxSlippageBps = Math.round(n * 100)));
                return true;
              }}
            />
          </Row>
          <Row label="Max data age" hint="New entries are blocked when market data is older than this.">
            <UnitInput
              label="Max data age"
              className="w-28"
              unit="s"
              value={String(doc.limits.maxDataAgeMs / 1000)}
              onCommit={(s) => {
                const n = Number(s);
                if (!Number.isFinite(n) || n <= 0 || n > 3600) return false;
                patch((d) => (d.limits.maxDataAgeMs = Math.round(n * 1000)));
                return true;
              }}
            />
          </Row>
          <Row label="Cooldown per token">
            <UnitInput
              label="Cooldown per token"
              className="w-28"
              unit="min"
              value={String(doc.limits.cooldownMs / 60_000)}
              onCommit={(s) => {
                const n = Number(s);
                if (!Number.isFinite(n) || n < 0 || n > 1440) return false;
                patch((d) => (d.limits.cooldownMs = Math.round(n * 60_000)));
                return true;
              }}
            />
          </Row>
          <Row label="Cost profile">
            <select aria-label="Cost profile" className={selectClass} value={doc.costProfileId} onChange={(e) => patch((d) => (d.costProfileId = e.target.value))}>
              {(costProfiles.length ? costProfiles : [{ id: doc.costProfileId, label: doc.costProfileId } as CostProfile]).map((c) => (
                <option key={c.id} value={c.id}>
                  {c.label} ({c.id})
                </option>
              ))}
            </select>
          </Row>
          {issuesFor("limits", validation?.errors).map((e, i) => (
            <p key={i} className="text-[12px] text-negative">
              {e.message}
            </p>
          ))}
        </div>
      </Section>
    </div>
  );
}

/** Compiler output: validity, issues, hash, plain-language policy and resource estimate. */
export function ValidationPanel({ validation, pending }: { validation: ValidationReport | null; pending: boolean }) {
  if (!validation) return <p className="text-[12.5px] text-fg-subtle">{pending ? "Validating…" : "Not validated yet."}</p>;
  const otherErrors = validation.errors;
  return (
    <div className="space-y-3" aria-live="polite">
      <div className="flex flex-wrap items-center gap-2">
        {validation.valid ? (
          <Badge variant="positive">
            <CheckCircle2 className="size-3" aria-hidden /> Compiles
          </Badge>
        ) : (
          <Badge variant="negative">
            <XCircle className="size-3" aria-hidden /> {validation.errors.length} error{validation.errors.length === 1 ? "" : "s"}
          </Badge>
        )}
        {validation.warnings.length > 0 && <Badge variant="warning">{validation.warnings.length} warning{validation.warnings.length === 1 ? "" : "s"}</Badge>}
        {pending && <span className="text-[11.5px] text-fg-subtle">re-validating…</span>}
        {validation.hash && (
          <span className="ml-auto font-mono text-[11px] text-fg-subtle" title={validation.hash}>
            {validation.hash.slice(0, 15)}…
          </span>
        )}
      </div>
      {otherErrors.length > 0 && (
        <ul className="space-y-1">
          {otherErrors.map((e, i) => (
            <li key={i} className="rounded-md border border-negative/25 bg-negative-soft px-2.5 py-1.5 text-[12px] text-fg">
              <span className="font-mono text-[10.5px] text-negative">{e.path}</span> {e.message}
            </li>
          ))}
        </ul>
      )}
      {validation.warnings.length > 0 && (
        <ul className="space-y-1">
          {validation.warnings.map((e, i) => (
            <li key={i} className="flex gap-2 rounded-md border border-warning/25 bg-warning-soft px-2.5 py-1.5 text-[12px] text-fg">
              <CircleHelp className="mt-0.5 size-3.5 shrink-0 text-warning" aria-hidden /> {e.message}
            </li>
          ))}
        </ul>
      )}
      {validation.policyLines.length > 0 && (
        <div>
          <p className="mb-1 text-[11px] font-semibold uppercase tracking-[0.12em] text-fg-subtle">In plain words</p>
          <ul className="list-disc space-y-1 pl-4 text-[12.5px] leading-snug text-fg-muted marker:text-fg-subtle">
            {validation.policyLines.map((l, i) => (
              <li key={i}>{l}</li>
            ))}
          </ul>
        </div>
      )}
      {validation.resources && (
        <p className="font-mono text-[10.5px] text-fg-subtle">
          plan: {validation.resources.nodes} nodes · depth {validation.resources.depth} · {validation.resources.features} features · ~{validation.resources.estStateBytesPerInstrument} B state/instrument
        </p>
      )}
    </div>
  );
}
