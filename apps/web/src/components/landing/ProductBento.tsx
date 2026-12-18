import {
  Activity,
  ArrowDownRight,
  ArrowUpRight,
  Check,
  FlaskConical,
  History,
  LineChart,
  Lock,
  MessagesSquare,
  Store,
  X as XIcon,
} from "lucide-react";
import { SectionHeader } from "@/components/ui/SectionHeader";
import { Badge } from "@/components/ui/Badge";
import { cn } from "@/lib/cn";
import { Reveal } from "./Reveal";
import { SpotlightCard } from "./Spotlight";

/* Deterministic synthetic series so server and client render identically. */
function mulberry32(seed: number) {
  let a = seed;
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const EQUITY: number[] = (() => {
  const r = mulberry32(42);
  const out = [100];
  for (let i = 1; i < 96; i++) {
    const prev = out[i - 1] ?? 100;
    const regime = i > 58 && i < 72 ? -0.55 : 0.12;
    out.push(prev + regime + (r() - 0.5) * 1.6);
  }
  return out;
})();

const DRAWDOWN: number[] = (() => {
  let peak = -Infinity;
  return EQUITY.map((v) => {
    peak = Math.max(peak, v);
    return ((v - peak) / peak) * 100;
  });
})();

export function ProductBento() {
  return (
    <section id="product" className="relative mx-auto max-w-[1200px] px-5 py-24 sm:px-8 sm:py-32" aria-labelledby="product-title">
      <Reveal>
        <SectionHeader
          id="product-title"
          eyebrow="The product"
          title={
            <>
              A research terminal that
              <br className="hidden sm:block" /> a first-time trader can use.
            </>
          }
          description="Studio, replay, paper trading, market discovery, optimization and operations — one engine underneath, the same rules in every mode."
        />
      </Reveal>

      <div className="mt-14 grid grid-cols-1 gap-4 lg:grid-cols-6">
        <Reveal className="lg:col-span-4">
          <StudioCard />
        </Reveal>
        <Reveal className="lg:col-span-2" delay={80}>
          <PaperCard />
        </Reveal>
        <Reveal className="lg:col-span-3">
          <MarketsCard />
        </Reveal>
        <Reveal className="lg:col-span-3" delay={80}>
          <BacktestCard />
        </Reveal>
        <Reveal className="lg:col-span-3">
          <OptimizeCard />
        </Reveal>
        <Reveal className="lg:col-span-3" delay={80}>
          <OpsCard />
        </Reveal>
      </div>
    </section>
  );
}

function CardShell({
  icon: Icon,
  title,
  kicker,
  children,
  badge,
  className,
}: {
  icon: typeof Activity;
  title: string;
  kicker: string;
  children: React.ReactNode;
  badge?: React.ReactNode;
  className?: string;
}) {
  return (
    <SpotlightCard className={cn("flex h-full flex-col overflow-hidden p-5 sm:p-6", className)}>
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="min-w-0 flex-1 basis-[260px]">
          <div className="flex items-center gap-2 text-[12px] font-medium text-fg-subtle">
            <Icon className="h-3.5 w-3.5 text-accent" aria-hidden="true" />
            {title}
          </div>
          <h3 className="mt-2 max-w-[38ch] text-[17px] font-semibold leading-snug tracking-tight text-fg">{kicker}</h3>
        </div>
        {badge}
      </div>
      <div className="mt-5 flex-1">{children}</div>
    </SpotlightCard>
  );
}

const Synthetic = () => <Badge variant="demo">Synthetic demo data</Badge>;

/* ---------------------------------------------------------------- Studio */
function StudioCard() {
  return (
    <CardShell
      icon={MessagesSquare}
      title="Strategy Studio"
      kicker="Chat on one side, the exact rules on the other — and a diff before anything changes."
    >
      <div className="grid grid-cols-1 gap-3 md:grid-cols-[1.1fr_1fr]">
        <div className="space-y-2.5">
          <div className="ml-auto max-w-[88%] rounded-2xl rounded-br-md bg-accent-soft px-3.5 py-2.5 text-[13px] leading-relaxed text-fg ring-1 ring-inset ring-accent/20">
            Tighten the stop to 8% and only trade pools older than 10 minutes.
          </div>
          <div className="max-w-[94%] rounded-2xl rounded-bl-md bg-white/[0.03] px-3.5 py-3 text-[13px] leading-relaxed text-fg-muted ring-1 ring-inset ring-line">
            <p className="text-fg">Proposed change to <span className="font-mono text-[12px] text-accent">r3 → r4</span></p>
            <p className="mt-1">Two rules change. Nothing is applied until you accept.</p>
            <div className="mt-2 flex flex-wrap gap-1.5">
              <Badge variant="neutral" className="whitespace-normal">assumption: age measured from pool creation</Badge>
            </div>
          </div>
        </div>
        <div className="min-w-0 overflow-x-auto rounded-xl bg-black/30 p-3 font-mono text-[12px] leading-[1.7] ring-1 ring-inset ring-line">
          <div className="mb-1.5 flex items-center justify-between text-[10px] uppercase tracking-[0.14em] text-fg-subtle">
            <span>semantic diff</span>
            <span>r3 → r4</span>
          </div>
          <div className="rounded bg-negative/[0.08] px-2 text-negative">− exits.stopLossBps 1000</div>
          <div className="rounded bg-positive/[0.08] px-2 text-positive">+ exits.stopLossBps 800</div>
          <div className="rounded bg-positive/[0.08] px-2 text-positive">+ universe.minInstrumentAgeMs 600000</div>
          <div className="px-2 text-fg-subtle">  entry.all[0] swap_count ≥ 20 / 60s</div>
          <div className="px-2 text-fg-subtle">  entry.all[1] liquidity ≥ 100 SOL</div>
          <div className="mt-2.5 flex gap-2 font-sans">
            <span className="inline-flex items-center gap-1 rounded-md bg-accent px-2.5 py-1 text-[11.5px] font-medium text-accent-fg">
              <Check className="h-3 w-3" aria-hidden="true" /> Accept as r4
            </span>
            <span className="inline-flex items-center gap-1 rounded-md bg-white/[0.05] px-2.5 py-1 text-[11.5px] text-fg-muted ring-1 ring-inset ring-line">
              <XIcon className="h-3 w-3" aria-hidden="true" /> Discard
            </span>
          </div>
        </div>
      </div>
      <div className="mt-4 grid grid-cols-2 gap-2 sm:grid-cols-4">
        {[
          { k: "compiler", v: "0 errors · 1 warning", c: "text-positive" },
          { k: "rules", v: "5 · depth 2", c: "text-fg-muted" },
          { k: "versions", v: "r1 → r4 · immutable", c: "text-fg-muted" },
          { k: "provider", v: "mock · balanced", c: "text-accent" },
        ].map((x) => (
          <div key={x.k} className="rounded-lg bg-white/[0.025] px-3 py-2 font-mono ring-1 ring-inset ring-line">
            <div className="text-[9.5px] uppercase tracking-[0.12em] text-fg-subtle">{x.k}</div>
            <div className={"mt-0.5 truncate text-[11.5px] " + x.c}>{x.v}</div>
          </div>
        ))}
      </div>
    </CardShell>
  );
}

/* ---------------------------------------------------------------- Paper */
const TIMELINE = [
  { t: "14:02:11", kind: "ENTRY", text: "rule entry.all passed · 2.0 SOL", tone: "accent" },
  { t: "14:02:11", kind: "RISK", text: "reserved · exposure 2.0 / 10.0", tone: "muted" },
  { t: "14:02:12", kind: "FILL", text: "simulated · fee 0.005 SOL", tone: "muted" },
  { t: "14:06:40", kind: "BLOCK", text: "cooldown_ms active · 22s left", tone: "warning" },
  { t: "14:09:03", kind: "EXIT", text: "max_hold_ms reached · time exit", tone: "positive" },
] as const;

function PaperCard() {
  return (
    <CardShell
      icon={LineChart}
      title="Paper trading"
      kicker="A decision timeline where a rejected trade is as explainable as a filled one."
      className="lg:min-h-full"
    >
      <ol className="relative space-y-3 border-l border-line pl-4">
        {TIMELINE.map((e, i) => (
          <li key={i} className="relative">
            <span
              aria-hidden="true"
              className={cn(
                "absolute -left-[21px] top-1.5 h-2 w-2 rounded-full ring-4 ring-surface",
                e.tone === "accent" && "bg-accent",
                e.tone === "muted" && "bg-fg-subtle",
                e.tone === "warning" && "bg-warning",
                e.tone === "positive" && "bg-positive",
              )}
            />
            <div className="flex items-baseline gap-2 font-mono text-[11px]">
              <span className="text-fg-subtle tabular">{e.t}</span>
              <span
                className={cn(
                  "font-semibold",
                  e.tone === "accent" && "text-accent",
                  e.tone === "muted" && "text-fg-muted",
                  e.tone === "warning" && "text-warning",
                  e.tone === "positive" && "text-positive",
                )}
              >
                {e.kind}
              </span>
            </div>
            <p className="mt-0.5 text-[12.5px] text-fg-muted">{e.text}</p>
          </li>
        ))}
      </ol>
      <div className="mt-4 flex items-center justify-between rounded-lg bg-warning-soft/60 px-3 py-2 text-[11.5px] text-warning ring-1 ring-inset ring-warning/25">
        <span className="font-semibold uppercase tracking-[0.08em]">Demo replay</span>
        <span className="text-warning/80">not live paper</span>
      </div>
    </CardShell>
  );
}

/* ---------------------------------------------------------------- Markets */
const MARKETS = [
  { sym: "SYN-KORA", venue: "fixture-curve", age: "18m", liq: "214.0", vol: "+12.4%", up: true, fresh: "0.4s", stale: false },
  { sym: "SYN-MIRA", venue: "fixture-amm", age: "2h 05m", liq: "390.2", vol: "−3.1%", up: false, fresh: "0.7s", stale: false },
  { sym: "SYN-ODEN", venue: "fixture-curve", age: "4m", liq: "—", vol: "+41.0%", up: true, fresh: "6.2s", stale: true },
  { sym: "SYN-VALE", venue: "fixture-dlmm", age: "53m", liq: "46.3", vol: "−0.8%", up: false, fresh: "0.3s", stale: false },
];

function MarketsCard() {
  return (
    <CardShell icon={Store} title="Market Explorer" kicker="Liquidity, age and freshness up front. Token safety is “Unknown” until verified — never “Safe”." badge={<Synthetic />}>
      <div className="-mx-1 overflow-x-auto">
        <table className="w-full text-left text-[12.5px] sm:min-w-[460px]">
          <caption className="sr-only">Synthetic example market table</caption>
          <thead>
            <tr className="font-mono text-[10px] uppercase tracking-[0.12em] text-fg-subtle">
              <th className="px-1 pb-2 font-medium">Instrument</th>
              <th className="px-1 pb-2 text-right font-medium">Liq. SOL</th>
              <th className="px-1 pb-2 text-right font-medium">1h</th>
              <th className="hidden px-1 pb-2 font-medium sm:table-cell">Data</th>
              <th className="px-1 pb-2 font-medium">Safety</th>
            </tr>
          </thead>
          <tbody className="tabular">
            {MARKETS.map((m) => (
              <tr key={m.sym} className="border-t border-line">
                <td className="px-1 py-2.5">
                  <div className="font-medium text-fg">{m.sym}</div>
                  <div className="font-mono text-[10.5px] text-fg-subtle">
                    {m.venue} · {m.age}
                  </div>
                </td>
                <td className="px-1 py-2.5 text-right text-fg-muted">{m.liq}</td>
                <td className={cn("px-1 py-2.5 text-right", m.up ? "text-positive" : "text-negative")}>
                  <span className="inline-flex items-center gap-0.5">
                    {m.up ? <ArrowUpRight className="h-3 w-3" aria-hidden="true" /> : <ArrowDownRight className="h-3 w-3" aria-hidden="true" />}
                    {m.vol}
                  </span>
                </td>
                <td className="hidden px-1 py-2.5 sm:table-cell">
                  <Badge variant={m.stale ? "warning" : "positive"}>{m.stale ? `stale ${m.fresh}` : `fresh ${m.fresh}`}</Badge>
                </td>
                <td className="px-1 py-2.5">
                  <Badge variant="neutral">Unknown</Badge>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </CardShell>
  );
}

/* ---------------------------------------------------------------- Backtest */
function BacktestCard() {
  const W = 520;
  const H1 = 130;
  const H2 = 48;
  const min = Math.min(...EQUITY) - 1;
  const max = Math.max(...EQUITY) + 1;
  const x = (i: number) => (i / (EQUITY.length - 1)) * W;
  const y = (v: number) => H1 - ((v - min) / (max - min)) * H1;
  const eqPath = EQUITY.map((v, i) => `${i ? "L" : "M"}${x(i).toFixed(1)},${y(v).toFixed(1)}`).join(" ");
  const ddMin = Math.min(...DRAWDOWN);
  const yd = (v: number) => (v / ddMin) * (H2 - 2);
  const ddPath = `M0,0 ${DRAWDOWN.map((v, i) => `L${x(i).toFixed(1)},${yd(v).toFixed(1)}`).join(" ")} L${W},0 Z`;
  const split = Math.round(EQUITY.length * 0.7);
  return (
    <CardShell icon={History} title="Backtesting Lab" kicker="Equity and drawdown with costs, delay and failed fills — and an explicit out-of-sample window." badge={<Synthetic />}>
      <figure>
        <svg viewBox={`0 0 ${W} ${H1 + H2 + 14}`} className="h-auto w-full" role="img" aria-label="Synthetic example equity curve with a drawdown panel below; the last 30% is marked as out-of-sample.">
          <defs>
            <linearGradient id="bt-eq" x1="0" x2="0" y1="0" y2="1">
              <stop offset="0" stopColor="#7cdcff" stopOpacity="0.22" />
              <stop offset="1" stopColor="#7cdcff" stopOpacity="0" />
            </linearGradient>
            <pattern id="bt-hatch" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
              <line x1="0" y1="0" x2="0" y2="6" stroke="rgb(255 255 255 / 0.05)" strokeWidth="2" />
            </pattern>
          </defs>
          <rect x={x(split)} y="0" width={W - x(split)} height={H1 + H2 + 14} fill="url(#bt-hatch)" />
          <line x1={x(split)} x2={x(split)} y1="0" y2={H1 + H2 + 14} stroke="rgb(255 255 255 / 0.18)" strokeDasharray="3 4" />
          <text x={x(split) + 6} y="12" className="fill-fg-subtle font-mono" fontSize="9.5">
            OUT-OF-SAMPLE
          </text>
          {[0.25, 0.5, 0.75].map((f) => (
            <line key={f} x1="0" x2={W} y1={H1 * f} y2={H1 * f} stroke="rgb(255 255 255 / 0.04)" />
          ))}
          <path d={`${eqPath} L${W},${H1} L0,${H1} Z`} fill="url(#bt-eq)" />
          <path d={eqPath} fill="none" stroke="#7cdcff" strokeWidth="1.6" strokeLinejoin="round" />
          <g transform={`translate(0 ${H1 + 12})`}>
            <line x1="0" x2={W} y1="0" y2="0" stroke="rgb(255 255 255 / 0.1)" />
            <path d={ddPath} fill="rgb(242 85 90 / 0.22)" stroke="#f2555a" strokeWidth="1" strokeLinejoin="round" />
          </g>
        </svg>
        <figcaption className="mt-3 grid grid-cols-4 gap-2 font-mono text-[10.5px] text-fg-subtle">
          {[
            ["fees", "incl."],
            ["delay", "250 ms"],
            ["failed fills", "shown"],
            ["seed", "0x2a"],
          ].map(([k, v]) => (
            <div key={k} className="rounded-md bg-white/[0.025] px-2 py-1.5 ring-1 ring-inset ring-line">
              <div className="uppercase tracking-[0.1em]">{k}</div>
              <div className="mt-0.5 text-fg-muted">{v}</div>
            </div>
          ))}
        </figcaption>
      </figure>
    </CardShell>
  );
}

/* ---------------------------------------------------------------- Optimize */
const CANDIDATES = [0.22, 0.31, 0.38, 0.44, 0.52, 0.57, 0.63, 0.66, 0.71, 0.79, 0.84];

function OptimizeCard() {
  return (
    <CardShell
      icon={FlaskConical}
      title="Optimization Lab"
      kicker="Candidates are selected on training data only. The holdout is opened once — and stays honest."
    >
      <div className="space-y-4">
        <div>
          <div className="mb-2 flex justify-between font-mono text-[10px] uppercase tracking-[0.12em] text-fg-subtle">
            <span>chronological split</span>
            <span>purge + embargo</span>
          </div>
          <div className="flex h-9 overflow-hidden rounded-lg text-[11px] font-medium ring-1 ring-inset ring-line">
            <div className="flex w-[55%] items-center justify-center bg-accent/[0.14] text-accent">Train</div>
            <div className="w-[2%] bg-[repeating-linear-gradient(45deg,transparent_0_3px,rgb(255_255_255/0.12)_3px_5px)]" aria-hidden="true" />
            <div className="flex w-[21%] items-center justify-center bg-white/[0.05] text-fg-muted">Validate</div>
            <div className="w-[2%] bg-[repeating-linear-gradient(45deg,transparent_0_3px,rgb(255_255_255/0.12)_3px_5px)]" aria-hidden="true" />
            <div className="flex w-[20%] items-center justify-center gap-1 bg-warning-soft text-warning"><Lock className="h-3 w-3" aria-hidden="true" />Holdout</div>
          </div>
        </div>
        <div className="rounded-xl bg-black/25 p-3 ring-1 ring-inset ring-line">
          <div className="mb-2 flex justify-between font-mono text-[10px] uppercase tracking-[0.12em] text-fg-subtle">
            <span>11 candidates · stop_loss_bps × window</span>
            <span>robustness</span>
          </div>
          <div className="relative h-16">
            <div className="absolute inset-x-0 top-1/2 h-px bg-line" aria-hidden="true" />
            {CANDIDATES.map((c, i) => (
              <span
                key={i}
                className={cn(
                  "absolute top-1/2 -translate-x-1/2 -translate-y-1/2 rounded-full",
                  i === 6 ? "h-3.5 w-3.5 bg-accent shadow-[0_0_0_4px_rgb(124_220_255/0.18)]" : "h-2 w-2 bg-fg-subtle/70",
                )}
                style={{ left: `${c * 100}%`, marginTop: `${((i * 37) % 5) * 5 - 10}px` }}
                aria-hidden="true"
              />
            ))}
          </div>
          <p className="mt-1 text-[12px] text-fg-muted">
            Selected candidate becomes a <span className="text-fg">new draft</span> — never an automatic change to a deployed strategy.
          </p>
        </div>
      </div>
    </CardShell>
  );
}

/* ---------------------------------------------------------------- Ops */
const HIST = [2, 5, 11, 19, 26, 22, 15, 9, 6, 4, 3, 2, 1, 1, 1];

function OpsCard() {
  const max = Math.max(...HIST);
  return (
    <CardShell
      icon={Activity}
      title="Operations"
      kicker="Stage-by-stage latency percentiles, queue depth, risk blocks — and a stop that is always reachable."
      badge={<Badge variant="neutral">Illustrative layout</Badge>}
    >
      <div className="rounded-xl bg-black/25 p-3 ring-1 ring-inset ring-line">
        <div className="mb-2 flex justify-between font-mono text-[10px] uppercase tracking-[0.12em] text-fg-subtle">
          <span>evaluate → decision</span>
          <span>p50 · p95 · p99</span>
        </div>
        <div className="flex h-24 items-end gap-[3px]" aria-hidden="true">
          {HIST.map((h, i) => (
            <div
              key={i}
              className={cn("flex-1 rounded-t-[3px]", i >= 12 ? "bg-warning/60" : i >= 9 ? "bg-accent/40" : "bg-accent/75")}
              style={{ height: `${(h / max) * 100}%` }}
            />
          ))}
        </div>
        <div className="mt-2 flex justify-between font-mono text-[10px] text-fg-subtle">
          <span>fast</span>
          <span>tail</span>
        </div>
      </div>
      <p className="mt-3 font-mono text-[11.5px] text-fg-subtle">
        Illustrative layout — real numbers come from <code className="rounded bg-white/[0.05] px-1.5 py-0.5 text-fg-muted">pnpm bench</code>
      </p>
    </CardShell>
  );
}
