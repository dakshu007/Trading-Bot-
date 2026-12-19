import { cn } from "@/lib/cn";
import { FlaskConical } from "lucide-react";

export function PageHeader({ title, description, actions, eyebrow }: { title: string; description?: React.ReactNode; actions?: React.ReactNode; eyebrow?: React.ReactNode }) {
  return (
    <div className="flex flex-col gap-4 border-b border-line px-4 py-5 sm:px-6 md:flex-row md:items-end md:justify-between">
      <div className="min-w-0">
        {eyebrow && <div className="mb-1.5 text-[11px] font-medium uppercase tracking-[0.14em] text-fg-subtle">{eyebrow}</div>}
        <h1 className="text-xl font-semibold tracking-tight text-fg sm:text-2xl">{title}</h1>
        {description && <p className="mt-1 max-w-2xl text-[13px] leading-relaxed text-fg-muted">{description}</p>}
      </div>
      {actions && <div className="flex flex-wrap items-center gap-2">{actions}</div>}
    </div>
  );
}

export function PageBody({ children, className }: { children: React.ReactNode; className?: string }) {
  return <div className={cn("space-y-6 px-4 py-6 sm:px-6", className)}>{children}</div>;
}

/** Persistent provenance label for synthetic fixture data. Required on every data screen. */
export function SyntheticNotice({ children, className }: { children?: React.ReactNode; className?: string }) {
  return (
    <div className={cn("flex items-start gap-2.5 rounded-lg border border-warning/25 bg-warning-soft px-3 py-2 text-[12.5px] leading-relaxed text-warning", className)}>
      <FlaskConical className="mt-0.5 size-3.5 shrink-0" aria-hidden />
      <span>
        <strong className="font-semibold">Synthetic demo data.</strong>{" "}
        {children ?? "Prices, pools and trades on this screen come from a deterministic synthetic fixture. They are not real market data, and simulated results do not predict live performance."}
      </span>
    </div>
  );
}

export function Panel({ title, actions, children, className, bodyClassName, description }: { title?: React.ReactNode; actions?: React.ReactNode; children: React.ReactNode; className?: string; bodyClassName?: string; description?: React.ReactNode }) {
  return (
    <section className={cn("min-w-0 rounded-xl border border-line bg-surface/60", className)}>
      {(title || actions) && (
        <header className="flex items-center justify-between gap-3 border-b border-line px-4 py-3">
          <div className="min-w-0">
            {title && <h2 className="text-[13px] font-semibold text-fg">{title}</h2>}
            {description && <p className="mt-0.5 text-[12px] text-fg-muted">{description}</p>}
          </div>
          {actions && <div className="flex shrink-0 items-center gap-2">{actions}</div>}
        </header>
      )}
      <div className={cn("p-4", bodyClassName)}>{children}</div>
    </section>
  );
}

export function Stat({ label, value, sub, tone, hint }: { label: string; value: React.ReactNode; sub?: React.ReactNode; tone?: "pos" | "neg" | "flat" | "warn"; hint?: string }) {
  return (
    <div className="min-w-0 rounded-xl border border-line bg-surface/60 px-4 py-3" title={hint}>
      <div className="text-[11px] font-medium uppercase tracking-[0.1em] text-fg-subtle">{label}</div>
      <div className={cn("tabular mt-1 truncate text-lg font-semibold", tone === "pos" && "text-positive", tone === "neg" && "text-negative", tone === "warn" && "text-warning", (!tone || tone === "flat") && "text-fg")}>{value}</div>
      {sub && <div className="tabular mt-0.5 truncate text-[12px] text-fg-muted">{sub}</div>}
    </div>
  );
}

export function KV({ items, className }: { items: [React.ReactNode, React.ReactNode][]; className?: string }) {
  return (
    <dl className={cn("grid grid-cols-[minmax(0,1fr)_auto] gap-x-4 gap-y-2 text-[13px]", className)}>
      {items.map(([k, v], i) => (
        <div key={i} className="contents">
          <dt className="text-fg-muted">{k}</dt>
          <dd className="tabular text-right text-fg">{v}</dd>
        </div>
      ))}
    </dl>
  );
}

export function Field({ label, hint, children, htmlFor }: { label: string; hint?: React.ReactNode; children: React.ReactNode; htmlFor?: string }) {
  return (
    <div className="space-y-1.5">
      <label htmlFor={htmlFor} className="block text-[12px] font-medium text-fg-muted">
        {label}
      </label>
      {children}
      {hint && <p className="text-[11.5px] text-fg-subtle">{hint}</p>}
    </div>
  );
}

export const inputClass =
  "h-9 w-full rounded-lg border border-line-strong bg-bg/60 px-3 text-[13px] text-fg placeholder:text-fg-subtle focus:border-accent/60 focus:outline-none focus:ring-2 focus:ring-accent/20 disabled:opacity-50";

export function Segmented<T extends string | number>({ value, options, onChange, label }: { value: T; options: { value: T; label: string }[]; onChange: (v: T) => void; label: string }) {
  return (
    <div role="radiogroup" aria-label={label} className="inline-flex rounded-lg border border-line-strong bg-bg/60 p-0.5">
      {options.map((o) => (
        <button type="button"
          key={String(o.value)}
          role="radio"
          aria-checked={o.value === value}
          onClick={() => onChange(o.value)}
          className={cn("h-7 rounded-md px-2.5 text-[12px] font-medium transition-colors", o.value === value ? "bg-surface-3 text-fg shadow-[inset_0_0_0_1px_var(--color-line-strong)]" : "text-fg-muted hover:text-fg")}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

export function Table({ children, className }: { children: React.ReactNode; className?: string }) {
  return (
    <div className={cn("overflow-x-auto", className)}>
      <table className="w-full border-collapse text-left text-[13px]">{children}</table>
    </div>
  );
}
export const th = "whitespace-nowrap border-b border-line px-3 py-2 text-[11px] font-medium uppercase tracking-[0.08em] text-fg-subtle";
export const td = "whitespace-nowrap border-b border-line/60 px-3 py-2 tabular";
