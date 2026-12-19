"use client";
import { useEffect, useState } from "react";
import Link from "next/link";
import { Check as CheckIcon, Copy } from "lucide-react";
import { useApi } from "@/lib/hooks";
import { Badge } from "@/components/ui";
import { Field, inputClass, Table, th, td } from "@/components/app/Page";
import { bps, ns, int } from "@/lib/format";
import { cn } from "@/lib/cn";
import type { LatencySummary, StrategyDetail, StrategySummary, StrategyVersion } from "@/lib/types-ops";

export function CopyButton({ value, label = "Copy" }: { value: string; label?: string }) {
  const [done, setDone] = useState(false);
  return (
    <button
      type="button"
      aria-label={`${label}: ${value}`}
      title={done ? "Copied" : label}
      onClick={async (e) => {
        e.stopPropagation();
        e.preventDefault();
        try {
          await navigator.clipboard.writeText(value);
          setDone(true);
          setTimeout(() => setDone(false), 1200);
        } catch {
          /* clipboard unavailable */
        }
      }}
      className="inline-grid size-6 place-items-center rounded-md text-fg-subtle hover:bg-white/5 hover:text-fg focus-visible:outline-2 focus-visible:outline-accent"
    >
      {done ? <CheckIcon className="size-3.5 text-positive" aria-hidden /> : <Copy className="size-3.5" aria-hidden />}
    </button>
  );
}

export function Mono({ children, className, title }: { children: React.ReactNode; className?: string; title?: string }) {
  return (
    <span title={title} className={cn("font-mono text-[12px] text-fg-muted", className)}>
      {children}
    </span>
  );
}

export function Change({ v, dp }: { v: number | null | undefined; dp?: number }) {
  if (v === null || v === undefined || !Number.isFinite(v)) return <span className="text-fg-subtle">—</span>;
  const cls = v > 0 ? "text-positive" : v < 0 ? "text-negative" : "text-fg-muted";
  return (
    <span className={cn("tabular", cls)}>
      <span aria-hidden>{v > 0 ? "▲ " : v < 0 ? "▼ " : ""}</span>
      {bps(v, { sign: true, dp })}
    </span>
  );
}

export function SafetyUnknown() {
  return (
    <Badge variant="neutral" title="No verified token safety data. Fixture metadata is untrusted.">
      Unknown
    </Badge>
  );
}

const sessionVariant: Record<string, "positive" | "warning" | "neutral" | "accent"> = {
  running: "positive",
  paused: "warning",
  stopped: "neutral",
  completed: "accent",
};

export function SessionStatusBadge({ status }: { status: string }) {
  return (
    <Badge variant={sessionVariant[status] ?? "neutral"}>
      <span aria-hidden className={cn("size-1.5 rounded-full bg-current", status === "running" && "animate-pulse")} />
      {status}
    </Badge>
  );
}

/** Two linked selects: strategy, then one of its immutable versions. */
export function StrategyVersionPicker({
  strategyId,
  version,
  onChange,
  idPrefix = "svp",
}: {
  strategyId: string;
  version: number | null;
  onChange: (strategyId: string, version: number | null, detail: StrategyVersion | null) => void;
  idPrefix?: string;
}) {
  const list = useApi<{ strategies: StrategySummary[] }>("/strategies");
  const detail = useApi<{ strategy: StrategyDetail }>(strategyId ? `/strategies/${strategyId}` : null);
  const strategies = list.data?.strategies ?? [];
  const versions = detail.data?.strategy.id === strategyId ? detail.data.strategy.versions : [];

  // Default to the first strategy and its latest version.
  useEffect(() => {
    if (!strategyId && strategies.length) onChange(strategies[0]!.id, null, null);
  }, [strategyId, strategies, onChange]);
  useEffect(() => {
    if (strategyId && versions.length) {
      const v = versions.find((x) => x.version === version) ?? versions[versions.length - 1]!;
      onChange(strategyId, v.version, v);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [strategyId, versions.length, version]);

  if (list.data && !strategies.length) {
    return (
      <p className="rounded-lg border border-dashed border-line-strong p-3 text-[13px] text-fg-muted">
        No saved strategies yet.{" "}
        <Link href="/studio" className="text-accent hover:underline">
          Build one in the Studio
        </Link>{" "}
        first.
      </p>
    );
  }

  return (
    <div className="grid gap-3 sm:grid-cols-[minmax(0,1fr)_140px]">
      <Field label="Strategy" htmlFor={`${idPrefix}-strategy`}>
        <select id={`${idPrefix}-strategy`} className={inputClass} value={strategyId} onChange={(e) => onChange(e.target.value, null, null)} disabled={!strategies.length}>
          {!strategies.length && <option>Loading…</option>}
          {strategies.map((s) => (
            <option key={s.id} value={s.id}>
              {s.name} ({s.id})
            </option>
          ))}
        </select>
      </Field>
      <Field label="Version (immutable)" htmlFor={`${idPrefix}-version`}>
        <select
          id={`${idPrefix}-version`}
          className={inputClass}
          value={version ?? ""}
          onChange={(e) => {
            const v = versions.find((x) => x.version === Number(e.target.value)) ?? null;
            onChange(strategyId, v?.version ?? null, v);
          }}
          disabled={!versions.length}
        >
          {!versions.length && <option value="">—</option>}
          {versions.map((v) => (
            <option key={v.version} value={v.version}>
              v{v.version}
            </option>
          ))}
        </select>
      </Field>
    </div>
  );
}

const STAGE_LABEL: Record<string, string> = {
  feature_update: "Feature update",
  strategy_evaluation: "Strategy evaluation",
  risk_check: "Risk evaluation",
  intent_build: "Intent build",
  end_to_end: "Event → decision",
  event_to_decision: "Event → decision",
  intent_durability: "Intent durability",
};

export function LatencyTable({ rows, caption, compact }: { rows: LatencySummary[]; caption?: string; compact?: boolean }) {
  const t = (v: number | null, n: number) => (n === 0 || v === null ? "—" : ns(v));
  return (
    <Table>
      {caption && <caption className="sr-only">{caption}</caption>}
      <thead>
        <tr>
          <th className={th}>Stage</th>
          {!compact && <th className={cn(th, "text-right")}>Samples</th>}
          <th className={cn(th, "text-right")}>p50</th>
          {!compact && <th className={cn(th, "text-right")}>p95</th>}
          <th className={cn(th, "text-right")}>p99</th>
          {!compact && <th className={cn(th, "text-right")}>p99.9</th>}
          <th className={cn(th, "text-right")}>max</th>
        </tr>
      </thead>
      <tbody>
        {rows.map((r) => (
          <tr key={r.stage}>
            <td className={cn(td, "font-sans", compact && "whitespace-normal")}>{STAGE_LABEL[r.stage] ?? r.stage.replace(/_/g, " ")}</td>
            {!compact && <td className={cn(td, "text-right text-fg-muted")}>{int(r.samples)}</td>}
            <td className={cn(td, "text-right")}>{t(r.p50Ns, r.samples)}</td>
            {!compact && <td className={cn(td, "text-right")}>{t(r.p95Ns, r.samples)}</td>}
            <td className={cn(td, "text-right")}>{t(r.p99Ns, r.samples)}</td>
            {!compact && (
              <td className={cn(td, "text-right text-fg-muted")} title={r.p999Ns === null ? "Not enough samples for p99.9" : undefined}>
                {r.p999Ns === null ? "n/a" : t(r.p999Ns, r.samples)}
              </td>
            )}
            <td className={cn(td, "text-right text-fg-muted")}>{t(r.maxNs, r.samples)}</td>
          </tr>
        ))}
      </tbody>
    </Table>
  );
}

export function useLocalStorage<T>(key: string, initial: T): [T, (v: T) => void] {
  const [v, setV] = useState<T>(initial);
  useEffect(() => {
    try {
      const raw = localStorage.getItem(key);
      if (raw !== null) setV(JSON.parse(raw) as T);
    } catch {
      /* ignore */
    }
  }, [key]);
  return [
    v,
    (nv: T) => {
      setV(nv);
      try {
        localStorage.setItem(key, JSON.stringify(nv));
      } catch {
        /* ignore */
      }
    },
  ];
}

export function Tabs<T extends string>({ value, onChange, tabs, label }: { value: T; onChange: (v: T) => void; tabs: { value: T; label: React.ReactNode }[]; label: string }) {
  return (
    <div role="tablist" aria-label={label} className="flex gap-1 overflow-x-auto border-b border-line">
      {tabs.map((t) => (
        <button type="button"
          key={t.value}
          role="tab"
          id={`tab-${t.value}`}
          aria-selected={t.value === value}
          aria-controls={`panel-${t.value}`}
          onClick={() => onChange(t.value)}
          className={cn(
            "-mb-px whitespace-nowrap border-b-2 px-3 py-2 text-[13px] font-medium transition-colors focus-visible:outline-2 focus-visible:outline-accent",
            t.value === value ? "border-accent text-fg" : "border-transparent text-fg-muted hover:text-fg",
          )}
        >
          {t.label}
        </button>
      ))}
    </div>
  );
}

/** Key/value list with a stable key column, for long values (hashes, venue lists, intervals). */
export function KVWide({ items, className }: { items: [React.ReactNode, React.ReactNode][]; className?: string }) {
  return (
    <dl className={cn("grid grid-cols-[minmax(110px,38%)_minmax(0,1fr)] gap-x-4 gap-y-2 text-[13px]", className)}>
      {items.map(([k, v], i) => (
        <div key={i} className="contents">
          <dt className="text-fg-muted">{k}</dt>
          <dd className="tabular min-w-0 break-words text-right text-fg">{v}</dd>
        </div>
      ))}
    </dl>
  );
}
