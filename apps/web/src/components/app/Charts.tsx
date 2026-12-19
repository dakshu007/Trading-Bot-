"use client";
import { useId, useMemo, useRef, useState } from "react";
import { cn } from "@/lib/cn";

export interface Pt {
  t: number;
  v: number;
}

const W = 800;

/** Y-range of the data. The span is at least `minRel` of the magnitude, so that a tiny change
 * (one 0.0001 SOL fee on a 10 SOL account) is not stretched into a chart-height "crash". */
function extent(vals: number[], pad = 0.06, minRel = 0.002): [number, number] {
  let lo = Infinity,
    hi = -Infinity;
  for (const v of vals) {
    if (!Number.isFinite(v)) continue;
    lo = Math.min(lo, v);
    hi = Math.max(hi, v);
  }
  if (!Number.isFinite(lo)) return [0, 1];
  if (lo === hi) {
    const d = Math.abs(lo) * 0.01 || 1;
    return [lo - d, hi + d];
  }
  const minSpan = Math.max(Math.abs(lo), Math.abs(hi)) * minRel;
  if (hi - lo < minSpan) {
    const mid = (hi + lo) / 2;
    return [mid - minSpan / 2, mid + minSpan / 2];
  }
  const d = (hi - lo) * pad;
  return [lo - d, hi + d];
}

/**
 * Lightweight SVG line/area chart. `summary` is the accessible description.
 * Hover shows the nearest point.
 */
export function LineChart({
  data,
  height = 220,
  color = "var(--color-accent)",
  baseline,
  area = true,
  markers,
  format = (v) => v.toFixed(2),
  formatT = (t) => new Date(t).toISOString().slice(11, 16),
  summary,
  className,
  negativeArea,
}: {
  data: Pt[];
  height?: number;
  color?: string;
  baseline?: number;
  area?: boolean;
  markers?: { t: number; label: string; color?: string }[];
  format?: (v: number) => string;
  formatT?: (t: number) => string;
  summary: string;
  className?: string;
  negativeArea?: boolean;
}) {
  const gid = useId().replace(/:/g, "");
  const ref = useRef<SVGSVGElement>(null);
  const [hover, setHover] = useState<number | null>(null);
  const H = height;
  const padL = 4,
    padR = 4,
    padT = 10,
    padB = 18;
  const { path, areaPath, sx, sy, lo, hi } = useMemo(() => {
    const t0 = data[0]?.t ?? 0;
    const t1 = data[data.length - 1]?.t ?? 1;
    const vals = data.map((d) => d.v);
    if (baseline !== undefined) vals.push(baseline);
    const [lo, hi] = extent(vals);
    const sx = (t: number) => padL + ((t - t0) / Math.max(1, t1 - t0)) * (W - padL - padR);
    const sy = (v: number) => padT + (1 - (v - lo) / (hi - lo)) * (H - padT - padB);
    let path = "";
    data.forEach((d, i) => {
      path += `${i ? "L" : "M"}${sx(d.t).toFixed(1)},${sy(d.v).toFixed(1)}`;
    });
    const base = negativeArea ? sy(Math.min(hi, Math.max(lo, 0))) : H - padB;
    const areaPath = data.length ? `${path}L${sx(data[data.length - 1]!.t).toFixed(1)},${base}L${sx(data[0]!.t).toFixed(1)},${base}Z` : "";
    return { path, areaPath, sx, sy, lo, hi };
  }, [data, H, baseline, negativeArea]);

  if (data.length < 2) {
    return (
      <div className={cn("grid place-items-center rounded-lg border border-dashed border-line text-[12px] text-fg-subtle", className)} style={{ height }}>
        Not enough data points to chart
      </div>
    );
  }

  const onMove = (e: React.MouseEvent) => {
    const r = ref.current?.getBoundingClientRect();
    if (!r) return;
    const x = ((e.clientX - r.left) / r.width) * W;
    let best = 0,
      bd = Infinity;
    for (let i = 0; i < data.length; i++) {
      const d = Math.abs(sx(data[i]!.t) - x);
      if (d < bd) {
        bd = d;
        best = i;
      }
    }
    setHover(best);
  };
  const h = hover !== null ? (data[hover] ?? null) : null;

  return (
    <figure className={cn("relative", className)}>
      <svg ref={ref} viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" className="block w-full" style={{ height }} role="img" aria-label={summary} onMouseMove={onMove} onMouseLeave={() => setHover(null)}>
        <defs>
          <linearGradient id={`g${gid}`} x1="0" x2="0" y1="0" y2="1">
            <stop offset="0%" stopColor={color} stopOpacity="0.28" />
            <stop offset="100%" stopColor={color} stopOpacity="0" />
          </linearGradient>
        </defs>
        {[0.25, 0.5, 0.75].map((f) => (
          <line key={f} x1={0} x2={W} y1={padT + f * (H - padT - padB)} y2={padT + f * (H - padT - padB)} stroke="var(--color-line)" strokeDasharray="2 4" vectorEffect="non-scaling-stroke" />
        ))}
        {baseline !== undefined && <line x1={0} x2={W} y1={sy(baseline)} y2={sy(baseline)} stroke="var(--color-fg-subtle)" strokeDasharray="4 4" strokeOpacity="0.6" vectorEffect="non-scaling-stroke" />}
        {markers?.map((m) => (
          <g key={m.t + m.label}>
            <line x1={sx(m.t)} x2={sx(m.t)} y1={padT} y2={H - padB} stroke={m.color ?? "var(--color-warning)"} strokeDasharray="3 3" strokeOpacity="0.7" vectorEffect="non-scaling-stroke" />
          </g>
        ))}
        {area && <path d={areaPath} fill={`url(#g${gid})`} />}
        <path d={path} fill="none" stroke={color} strokeWidth={1.6} vectorEffect="non-scaling-stroke" strokeLinejoin="round" />
        {h && (
          <>
            <line x1={sx(h.t)} x2={sx(h.t)} y1={padT} y2={H - padB} stroke="var(--color-fg-subtle)" strokeOpacity="0.5" vectorEffect="non-scaling-stroke" />
            <circle cx={sx(h.t)} cy={sy(h.v)} r={3.5} fill={color} stroke="var(--color-bg)" strokeWidth={1.5} vectorEffect="non-scaling-stroke" />
          </>
        )}
      </svg>
      <div className="pointer-events-none absolute left-1 top-0 font-mono text-[10px] text-fg-subtle">{format(hi)}</div>
      <div className="pointer-events-none absolute bottom-4 left-1 font-mono text-[10px] text-fg-subtle">{format(lo)}</div>
      <div className="pointer-events-none absolute bottom-0 left-1 right-1 flex justify-between font-mono text-[10px] text-fg-subtle">
        <span>{formatT(data[0]!.t)}</span>
        {markers?.map((m) => (
          <span key={m.label} className="text-warning/80">
            {m.label}
          </span>
        ))}
        <span>{formatT(data[data.length - 1]!.t)}</span>
      </div>
      {h && (
        <div className="pointer-events-none absolute right-2 top-1 rounded-md border border-line-strong bg-bg/90 px-2 py-1 font-mono text-[11px] text-fg shadow-lg backdrop-blur">
          {formatT(h.t)} · <span className="text-accent">{format(h.v)}</span>
        </div>
      )}
      <figcaption className="sr-only">{summary}</figcaption>
    </figure>
  );
}

export interface Candle {
  t: number;
  o: number;
  h: number;
  l: number;
  c: number;
  v?: number;
}

export function CandleChart({ candles, height = 260, summary, format = (v: number) => v.toPrecision(4) }: { candles: Candle[]; height?: number; summary: string; format?: (v: number) => string }) {
  const H = height;
  const padT = 8,
    padB = 16;
  const ref = useRef<SVGSVGElement>(null);
  const [hover, setHover] = useState<number | null>(null);
  if (candles.length < 2) return <div className="grid place-items-center text-[12px] text-fg-subtle" style={{ height }}>No candles in range</div>;
  const [lo, hi] = extent(candles.flatMap((c) => [c.l, c.h]), 0.04);
  const n = candles.length;
  const bw = W / n;
  const sy = (v: number) => padT + (1 - (v - lo) / (hi - lo)) * (H - padT - padB);
  const h = hover !== null ? (candles[hover] ?? null) : null;
  return (
    <figure className="relative">
      <svg
        ref={ref}
        viewBox={`0 0 ${W} ${H}`}
        preserveAspectRatio="none"
        className="block w-full"
        style={{ height }}
        role="img"
        aria-label={summary}
        onMouseMove={(e) => {
          const r = ref.current?.getBoundingClientRect();
          if (!r) return;
          setHover(Math.min(n - 1, Math.max(0, Math.floor(((e.clientX - r.left) / r.width) * n))));
        }}
        onMouseLeave={() => setHover(null)}
      >
        {[0.25, 0.5, 0.75].map((f) => (
          <line key={f} x1={0} x2={W} y1={padT + f * (H - padT - padB)} y2={padT + f * (H - padT - padB)} stroke="var(--color-line)" strokeDasharray="2 4" vectorEffect="non-scaling-stroke" />
        ))}
        {candles.map((c, i) => {
          const up = c.c >= c.o;
          const col = up ? "var(--color-positive)" : "var(--color-negative)";
          const x = i * bw + bw / 2;
          const y1 = sy(Math.max(c.o, c.c));
          const y2 = sy(Math.min(c.o, c.c));
          return (
            <g key={c.t} opacity={hover === null || hover === i ? 1 : 0.55}>
              <line x1={x} x2={x} y1={sy(c.h)} y2={sy(c.l)} stroke={col} vectorEffect="non-scaling-stroke" />
              <rect x={x - bw * 0.32} width={Math.max(0.6, bw * 0.64)} y={y1} height={Math.max(0.8, y2 - y1)} fill={col} />
            </g>
          );
        })}
      </svg>
      <div className="pointer-events-none absolute left-1 top-0 font-mono text-[10px] text-fg-subtle">{format(hi)}</div>
      <div className="pointer-events-none absolute bottom-3 left-1 font-mono text-[10px] text-fg-subtle">{format(lo)}</div>
      {h && (
        <div className="pointer-events-none absolute right-2 top-1 rounded-md border border-line-strong bg-bg/90 px-2 py-1 font-mono text-[11px] text-fg-muted shadow-lg">
          {new Date(h.t).toISOString().slice(11, 16)} UTC · O {format(h.o)} H {format(h.h)} L {format(h.l)} C <span className="text-fg">{format(h.c)}</span>
        </div>
      )}
      <figcaption className="sr-only">{summary}</figcaption>
    </figure>
  );
}

export function Histogram({ bins, height = 140, summary, labelFor }: { bins: { lo: number; hi: number; count: number }[]; height?: number; summary: string; labelFor?: (lo: number, hi: number) => string }) {
  const max = Math.max(1, ...bins.map((b) => b.count));
  if (!bins.length) return <div className="grid place-items-center text-[12px] text-fg-subtle" style={{ height }}>No closed trades</div>;
  return (
    <figure>
      <div className="flex items-end gap-[3px]" style={{ height }} role="img" aria-label={summary}>
        {bins.map((b, i) => {
          const neg = b.hi <= 0;
          return (
            <div key={i} className="group relative flex-1" style={{ height: "100%" }} title={`${labelFor ? labelFor(b.lo, b.hi) : `${b.lo}…${b.hi}`}: ${b.count}`}>
              <div className={cn("absolute bottom-0 w-full rounded-t-[3px]", neg ? "bg-negative/70" : "bg-positive/70")} style={{ height: `${(b.count / max) * 100}%`, minHeight: b.count ? 2 : 0 }} />
            </div>
          );
        })}
      </div>
      <figcaption className="sr-only">{summary}</figcaption>
    </figure>
  );
}

export function Sparkline({ values, className, positive }: { values: number[]; className?: string; positive?: boolean }) {
  if (values.length < 2) return <span className={cn("inline-block h-6 w-20", className)} />;
  const [lo, hi] = extent(values, 0.1);
  const d = values.map((v, i) => `${i ? "L" : "M"}${((i / (values.length - 1)) * 100).toFixed(1)},${(24 - ((v - lo) / (hi - lo)) * 24).toFixed(1)}`).join("");
  const up = positive ?? values[values.length - 1]! >= values[0]!;
  return (
    <svg viewBox="0 0 100 24" preserveAspectRatio="none" className={cn("h-6 w-20", className)} aria-hidden>
      <path d={d} fill="none" stroke={up ? "var(--color-positive)" : "var(--color-negative)"} strokeWidth={1.4} vectorEffect="non-scaling-stroke" />
    </svg>
  );
}
