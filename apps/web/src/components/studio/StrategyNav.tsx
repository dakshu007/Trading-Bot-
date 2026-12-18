"use client";
import Link from "next/link";
import { BookOpen, ExternalLink, FilePlus2, GitBranch, Layers } from "lucide-react";
import type { StrategyDetail, StrategySummary, Template } from "@/lib/types-studio";
import { ago, shortHash } from "@/lib/format";
import { cn } from "@/lib/cn";
import { Skeleton } from "@/components/app/States";

function Heading({ icon: Icon, children }: { icon: typeof Layers; children: React.ReactNode }) {
  return (
    <h3 className="flex items-center gap-1.5 px-2 text-[11px] font-semibold uppercase tracking-[0.12em] text-fg-subtle">
      <Icon className="size-3.5" aria-hidden /> {children}
    </h3>
  );
}

export function StrategyNav({
  strategies,
  loading,
  templates,
  current,
  activeVersion,
  onOpenStrategy,
  onOpenVersion,
  onTemplate,
  onBlank,
  onCompare,
}: {
  strategies: StrategySummary[] | null;
  loading: boolean;
  templates: Template[] | null;
  current: StrategyDetail | null;
  activeVersion: number | null;
  onOpenStrategy: (id: string) => void;
  onOpenVersion: (v: number) => void;
  onTemplate: (t: Template) => void;
  onBlank: () => void;
  onCompare: () => void;
}) {
  return (
    <div className="space-y-6 p-3">
      <section className="space-y-1.5">
        <Heading icon={Layers}>Your strategies</Heading>
        {loading && !strategies ? (
          <div className="space-y-1.5 px-2">
            <Skeleton className="h-8" />
            <Skeleton className="h-8" />
          </div>
        ) : strategies && strategies.length > 0 ? (
          <ul className="space-y-0.5">
            {strategies.map((s) => (
              <li key={s.id}>
                <button
                  type="button"
                  onClick={() => onOpenStrategy(s.id)}
                  aria-current={current?.id === s.id ? "true" : undefined}
                  className={cn("w-full rounded-lg px-2 py-1.5 text-left transition-colors hover:bg-white/[0.04]", current?.id === s.id && "bg-accent-soft/50 ring-1 ring-inset ring-accent/25")}
                >
                  <span className="block truncate text-[13px] font-medium text-fg">{s.name}</span>
                  <span className="block font-mono text-[10.5px] text-fg-subtle">
                    v{s.latestVersion} · {s.versions} version{s.versions === 1 ? "" : "s"} · {ago(s.updatedMs ?? s.createdMs)}
                  </span>
                </button>
              </li>
            ))}
          </ul>
        ) : (
          <p className="px-2 text-[12px] text-fg-subtle">No saved strategies yet. Save a draft to create one.</p>
        )}
      </section>

      {current && (
        <section className="space-y-1.5">
          <div className="flex items-center justify-between pr-1">
            <Heading icon={GitBranch}>Versions</Heading>
            <Link href={`/strategies/${current.id}`} className="inline-flex items-center gap-1 rounded px-1 text-[11px] text-fg-muted hover:text-accent">
              Lineage <ExternalLink className="size-3" aria-hidden />
            </Link>
          </div>
          <ol className="space-y-0.5">
            {[...current.versions].reverse().map((v) => (
              <li key={v.version}>
                <button
                  type="button"
                  onClick={() => onOpenVersion(v.version)}
                  aria-current={activeVersion === v.version ? "true" : undefined}
                  className={cn("flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left hover:bg-white/[0.04]", activeVersion === v.version && "bg-white/[0.05]")}
                >
                  <span className={cn("rounded px-1.5 font-mono text-[11px]", activeVersion === v.version ? "bg-accent text-accent-fg" : "bg-white/[0.06] text-fg-muted")}>v{v.version}</span>
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-[12px] text-fg">{v.note || "—"}</span>
                    <span className="block font-mono text-[10px] text-fg-subtle">
                      {v.source} · {shortHash(v.hash, 6)}
                    </span>
                  </span>
                </button>
              </li>
            ))}
          </ol>
          {current.versions.length > 1 && (
            <button type="button" onClick={onCompare} className="w-full rounded-lg border border-line-strong px-2 py-1.5 text-[12px] text-fg-muted hover:border-accent/50 hover:text-fg">
              Compare versions…
            </button>
          )}
        </section>
      )}

      <section className="space-y-1.5">
        <Heading icon={BookOpen}>Start from a template</Heading>
        {templates ? (
          <ul className="space-y-0.5">
            {templates.map((t) => (
              <li key={t.id}>
                <button type="button" onClick={() => onTemplate(t)} className="w-full rounded-lg px-2 py-1.5 text-left hover:bg-white/[0.04]">
                  <span className="flex items-center gap-1.5">
                    <span className="truncate text-[12.5px] font-medium text-fg">{t.doc.name}</span>
                    <span className="shrink-0 rounded bg-white/[0.06] px-1 text-[9.5px] uppercase tracking-wide text-fg-subtle">{t.level}</span>
                  </span>
                  <span className="line-clamp-2 block text-[11.5px] leading-snug text-fg-muted">{t.summary}</span>
                </button>
              </li>
            ))}
          </ul>
        ) : (
          <div className="space-y-1.5 px-2">
            <Skeleton className="h-10" />
            <Skeleton className="h-10" />
          </div>
        )}
        <button type="button" onClick={onBlank} className="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left text-[12.5px] text-fg-muted hover:bg-white/[0.04] hover:text-fg">
          <FilePlus2 className="size-3.5" aria-hidden /> Blank strategy (visual builder)
        </button>
        <p className="px-2 text-[10.5px] leading-snug text-fg-subtle">Templates are educational examples on synthetic data, not recommendations.</p>
      </section>
    </div>
  );
}
