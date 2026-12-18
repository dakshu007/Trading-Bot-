"use client";

import { useEffect, useMemo, useRef, useState } from "react";
import { Check, CircleHelp, Cpu, ShieldCheck, Sparkles, X as XIcon } from "lucide-react";
import { cn } from "@/lib/cn";

/* ------------------------------------------------------------------------------------------------
 * A scripted, synthetic demo replay. Every number below is invented for illustration and is
 * labelled "Synthetic demo replay" in the UI. It shows the product flow, not real results.
 * ---------------------------------------------------------------------------------------------- */

const PROMPT =
  "Find unusually active tokens, skip illiquid pools, risk 2 SOL per trade, stop out at −8% and take profit at +15%.";

type Tri = "pass" | "fail" | "unknown" | "idle";
type Exit = "idle" | "armed" | "hit";
type Tone = "neutral" | "entry" | "block" | "exit-pos" | "exit-neg" | "warn";

interface Tick {
  t: string;
  event: string;
  token: string;
  swaps: string;
  liq: string;
  r1: Tri;
  r2: Tri;
  sl: Exit;
  tp: Exit;
  log: string;
  tone: Tone;
  equity: number;
}

const TICKS: Tick[] = [
  { t: "00:04.112", event: "swap", token: "SYN-KORA", swaps: "7", liq: "212", r1: "fail", r2: "pass", sl: "idle", tp: "idle", log: "SKIP  swap_count 7 < 20", tone: "neutral", equity: 100 },
  { t: "00:06.940", event: "swap", token: "SYN-ODEN", swaps: "24", liq: "—", r1: "pass", r2: "unknown", sl: "idle", tp: "idle", log: "SKIP  liquidity unknown — missing data is not evidence", tone: "warn", equity: 100 },
  { t: "00:09.305", event: "swap", token: "SYN-VALE", swaps: "31", liq: "46", r1: "pass", r2: "fail", sl: "idle", tp: "idle", log: "SKIP  liquidity 46 SOL < 100 SOL", tone: "neutral", equity: 100 },
  { t: "00:12.418", event: "swap", token: "SYN-KORA", swaps: "22", liq: "214", r1: "pass", r2: "pass", sl: "armed", tp: "armed", log: "ENTRY intent 2.000 SOL · risk ✓ reserved", tone: "entry", equity: 100 },
  { t: "00:12.671", event: "fill", token: "SYN-KORA", swaps: "22", liq: "214", r1: "pass", r2: "pass", sl: "armed", tp: "armed", log: "FILL  sim · delay 250ms · fee 0.0050 SOL", tone: "neutral", equity: 99.7 },
  { t: "00:15.020", event: "swap", token: "SYN-MIRA", swaps: "40", liq: "380", r1: "pass", r2: "pass", sl: "armed", tp: "armed", log: "BLOCK risk: max_open_positions (1)", tone: "block", equity: 101.2 },
  { t: "00:21.884", event: "swap", token: "SYN-KORA", swaps: "35", liq: "231", r1: "pass", r2: "pass", sl: "armed", tp: "armed", log: "HOLD  KORA +6.2% · stop −8% · target +15%", tone: "neutral", equity: 103.1 },
  { t: "00:29.537", event: "swap", token: "SYN-KORA", swaps: "51", liq: "248", r1: "pass", r2: "pass", sl: "armed", tp: "hit", log: "EXIT  take_profit +15.4% gross", tone: "exit-pos", equity: 106.4 },
  { t: "00:33.102", event: "swap", token: "SYN-MIRA", swaps: "35", liq: "390", r1: "pass", r2: "pass", sl: "armed", tp: "armed", log: "ENTRY intent 2.000 SOL · risk ✓ reserved", tone: "entry", equity: 106.1 },
  { t: "00:41.760", event: "swap", token: "SYN-MIRA", swaps: "18", liq: "362", r1: "fail", r2: "pass", sl: "hit", tp: "armed", log: "EXIT  stop_loss −8.1% · slippage within 50 bps", tone: "exit-neg", equity: 102.6 },
  { t: "00:44.009", event: "health", token: "feed", swaps: "—", liq: "—", r1: "unknown", r2: "unknown", sl: "idle", tp: "idle", log: "FEED  stale 1.4s > maxDataAge 1.0s · entries frozen", tone: "warn", equity: 102.6 },
];

const TYPE_MS = 26;
const TICK_MS = 1150;

type Phase = "typing" | "parsing" | "rules" | "running" | "done";

function usePrefersReducedMotion() {
  const [reduced, setReduced] = useState(false);
  useEffect(() => {
    const mq = window.matchMedia("(prefers-reduced-motion: reduce)");
    setReduced(mq.matches);
    const on = () => setReduced(mq.matches);
    mq.addEventListener("change", on);
    return () => mq.removeEventListener("change", on);
  }, []);
  return reduced;
}

export function HeroTerminal() {
  const reduced = usePrefersReducedMotion();
  const rootRef = useRef<HTMLDivElement>(null);
  const [visible, setVisible] = useState(true);
  const [chars, setChars] = useState(0);
  const [phase, setPhase] = useState<Phase>("typing");
  const [tick, setTick] = useState(-1);
  const [cycle, setCycle] = useState(0);

  // Pause when offscreen or tab hidden.
  useEffect(() => {
    const el = rootRef.current;
    if (!el || typeof IntersectionObserver === "undefined") return;
    const io = new IntersectionObserver(([e]) => setVisible(Boolean(e?.isIntersecting)), { threshold: 0.05 });
    io.observe(el);
    const onVis = () => setVisible(!document.hidden && el.getBoundingClientRect().bottom > 0);
    document.addEventListener("visibilitychange", onVis);
    return () => {
      io.disconnect();
      document.removeEventListener("visibilitychange", onVis);
    };
  }, []);

  // Reduced motion: jump to a static final frame.
  useEffect(() => {
    if (!reduced) return;
    setChars(PROMPT.length);
    setPhase("done");
    setTick(TICKS.length - 1);
  }, [reduced]);

  // The scripted timeline.
  useEffect(() => {
    if (reduced || !visible) return;
    let timer: ReturnType<typeof setTimeout>;
    if (phase === "typing") {
      if (chars < PROMPT.length) {
        timer = setTimeout(() => setChars((c) => Math.min(PROMPT.length, c + (Math.random() < 0.15 ? 2 : 1))), TYPE_MS);
      } else {
        timer = setTimeout(() => setPhase("parsing"), 450);
      }
    } else if (phase === "parsing") {
      timer = setTimeout(() => setPhase("rules"), 900);
    } else if (phase === "rules") {
      timer = setTimeout(() => {
        setPhase("running");
        setTick(0);
      }, 1300);
    } else if (phase === "running") {
      if (tick < TICKS.length - 1) {
        timer = setTimeout(() => setTick((t) => t + 1), TICK_MS);
      } else {
        timer = setTimeout(() => setPhase("done"), 2600);
      }
    } else if (phase === "done") {
      timer = setTimeout(() => {
        setChars(0);
        setTick(-1);
        setPhase("typing");
        setCycle((c) => c + 1);
      }, 3200);
    }
    return () => clearTimeout(timer);
  }, [phase, chars, tick, visible, reduced]);

  const current = tick >= 0 ? TICKS[tick] : undefined;
  const showRules = phase === "rules" || phase === "running" || phase === "done";
  const logs = useMemo(() => (tick >= 0 ? TICKS.slice(Math.max(0, tick - 5), tick + 1) : []), [tick]);
  const equity = useMemo(() => [100, ...TICKS.slice(0, Math.max(0, tick + 1)).map((t) => t.equity)], [tick]);

  return (
    <div
      ref={rootRef}
      role="img"
      aria-label="Synthetic demo replay: a plain-language prompt is converted into four rules — swap count at least 20 in 60 seconds, liquidity at least 100 SOL, an 8% stop loss and a 15% take profit. A synthetic event stream then shows rules passing, failing or unknown, a risk block on max open positions, a take-profit exit, a stop-loss exit and entries frozen on a stale feed."
      className="relative"
    >
      {/* Glow under the window */}
      <div aria-hidden="true" className="absolute -inset-x-10 -top-10 bottom-0 -z-10 rounded-[40px] bg-[radial-gradient(60%_50%_at_50%_30%,rgb(124_220_255/0.16),transparent_70%)] blur-2xl" />

      <div className="overflow-hidden rounded-2xl border border-line-strong bg-[#0c0e11]/90 shadow-[0_40px_120px_-30px_rgb(0_0_0/0.9),0_0_0_1px_rgb(255_255_255/0.03)_inset] backdrop-blur-xl">
        {/* Window chrome */}
        <div className="flex items-center gap-3 border-b border-line bg-white/[0.015] px-4 py-2.5">
          <div className="flex gap-1.5" aria-hidden="true">
            <span className="h-2.5 w-2.5 rounded-full bg-white/10" />
            <span className="h-2.5 w-2.5 rounded-full bg-white/10" />
            <span className="h-2.5 w-2.5 rounded-full bg-white/10" />
          </div>
          <div className="flex min-w-0 items-center gap-2 font-mono text-[11.5px] text-fg-subtle">
            <span className="truncate">studio / strategy-draft</span>
            <span className="hidden text-fg-subtle/60 sm:inline">·</span>
            <span className="hidden sm:inline">rev {cycle % 2 === 0 ? "r1" : "r2"}</span>
          </div>
          <span className="ml-auto inline-flex items-center gap-1.5 rounded-full bg-warning-soft px-2 py-0.5 font-mono text-[10px] font-semibold uppercase tracking-[0.1em] text-warning ring-1 ring-inset ring-warning/30">
            <span className="h-1.5 w-1.5 rounded-full bg-warning animate-pulse-soft" aria-hidden="true" />
            Synthetic demo replay
          </span>
        </div>

        <div className="grid grid-cols-1 lg:grid-cols-[1.08fr_1fr]">
          {/* LEFT: intent → rules */}
          <div className="min-w-0 border-b border-line p-4 sm:p-5 lg:border-b-0 lg:border-r">
            <div className="mb-2 flex items-center gap-2 text-[11px] font-medium uppercase tracking-[0.14em] text-fg-subtle">
              <Sparkles className="h-3.5 w-3.5 text-accent" aria-hidden="true" /> Your idea
            </div>
            <div className="min-h-[76px] rounded-xl bg-white/[0.025] p-3.5 text-[14px] leading-relaxed text-fg shadow-[inset_0_0_0_1px_var(--color-line)]">
              {PROMPT.slice(0, chars)}
              {phase === "typing" && <span className="ml-0.5 inline-block h-[1.05em] w-[2px] translate-y-[3px] bg-accent animate-blink" aria-hidden="true" />}
            </div>

            <div className="mt-3 flex h-6 items-center gap-2 font-mono text-[11.5px]">
              {phase === "parsing" && (
                <span className="inline-flex items-center gap-2 text-fg-muted">
                  <span className="h-3 w-3 animate-spin rounded-full border-[1.5px] border-accent/30 border-t-accent" aria-hidden="true" />
                  compiling to canonical rules…
                </span>
              )}
              {showRules && (
                <span className="inline-flex items-center gap-2 text-fg-muted animate-fade-up">
                  <ShieldCheck className="h-3.5 w-3.5 text-positive" aria-hidden="true" />
                  <span>4 rules · validated ·</span>
                  <span className="text-accent">sha256:9f3c…a21e</span>
                </span>
              )}
            </div>

            <div className="mt-2 grid grid-cols-2 gap-2 [&>*]:min-w-0">
              <RuleCard
                show={showRules}
                delay={0}
                group="Entry · all"
                label="swap_count"
                expr="≥ 20 / 60s"
                live={current ? `${current.swaps}` : undefined}
                state={current?.r1 ?? "idle"}
              />
              <RuleCard
                show={showRules}
                delay={90}
                group="Entry · all"
                label="liquidity"
                expr="≥ 100 SOL"
                live={current ? `${current.liq}` : undefined}
                state={current?.r2 ?? "idle"}
              />
              <ExitCard show={showRules} delay={180} label="stop_loss" expr="−8.00%" state={current?.sl ?? "idle"} tone="neg" />
              <ExitCard show={showRules} delay={270} label="take_profit" expr="+15.00%" state={current?.tp ?? "idle"} tone="pos" />
            </div>

            <div
              className={cn(
                "mt-2 flex flex-wrap items-center gap-x-4 gap-y-1 rounded-lg px-3 py-2 font-mono text-[11px] text-fg-subtle shadow-[inset_0_0_0_1px_var(--color-line)] transition-opacity duration-500",
                showRules ? "opacity-100" : "opacity-30",
              )}
            >
              <span>size <span className="text-fg-muted">2.000 SOL</span></span>
              <span>max_open <span className="text-fg-muted">1</span></span>
              <span>slippage <span className="text-fg-muted">≤ 50 bps</span></span>
              <span>data_age <span className="text-fg-muted">≤ 1.0s</span></span>
            </div>
          </div>

          {/* RIGHT: engine */}
          <div className="flex min-w-0 flex-col p-4 sm:p-5">
            <div className="mb-2 flex items-center gap-2 text-[11px] font-medium uppercase tracking-[0.14em] text-fg-subtle">
              <Cpu className="h-3.5 w-3.5 text-accent" aria-hidden="true" /> Deterministic engine
              <span className="ml-auto font-mono normal-case tracking-normal text-fg-subtle">
                {current ? `t+${current.t}` : "idle"}
              </span>
            </div>

            <Sparkline values={equity} />

            <div className="mt-3 grid grid-cols-3 gap-2 font-mono text-[11px] [&>*]:min-w-0">
              <Stat label="event" value={current ? current.event : "—"} />
              <Stat label="instrument" value={current ? current.token : "—"} />
              <Stat label="virtual eq." value={current ? current.equity.toFixed(1) : "100.0"} />
            </div>

            <div className="mt-3 flex-1 rounded-xl bg-black/30 p-2.5 shadow-[inset_0_0_0_1px_var(--color-line)]">
              <div className="mb-1.5 flex items-center justify-between px-1 font-mono text-[10px] uppercase tracking-[0.14em] text-fg-subtle">
                <span>decision trace</span>
                <span>rule · risk · order</span>
              </div>
              <ol className="flex min-h-[150px] flex-col justify-end gap-1 font-mono text-[11.5px] leading-[1.55]" aria-live="off">
                {logs.length === 0 && (
                  <li className="px-1 text-fg-subtle">waiting for validated rules…</li>
                )}
                {logs.map((l, i) => (
                  <li
                    key={`${cycle}-${l.t}`}
                    className={cn(
                      "flex gap-2.5 rounded-md px-1.5 py-0.5 animate-fade-up",
                      i === logs.length - 1 && "bg-white/[0.03]",
                    )}
                  >
                    <span className="shrink-0 text-fg-subtle">{l.t}</span>
                    <span className={cn("truncate", toneClass(l.tone))}>{l.log}</span>
                  </li>
                ))}
              </ol>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}

function toneClass(t: Tone) {
  switch (t) {
    case "entry":
      return "text-accent";
    case "block":
      return "text-warning";
    case "exit-pos":
      return "text-positive";
    case "exit-neg":
      return "text-negative";
    case "warn":
      return "text-warning";
    default:
      return "text-fg-muted";
  }
}

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-lg bg-white/[0.02] px-2.5 py-2 shadow-[inset_0_0_0_1px_var(--color-line)]">
      <div className="text-[9.5px] uppercase tracking-[0.12em] text-fg-subtle">{label}</div>
      <div className="mt-0.5 truncate text-fg tabular">{value}</div>
    </div>
  );
}

const TRI_STYLE: Record<Tri, { ring: string; chip: string; text: string; Icon: typeof Check }> = {
  pass: { ring: "ring-positive/35 bg-positive/[0.06]", chip: "bg-positive-soft text-positive", text: "PASS", Icon: Check },
  fail: { ring: "ring-negative/30 bg-negative/[0.05]", chip: "bg-negative-soft text-negative", text: "FAIL", Icon: XIcon },
  unknown: { ring: "ring-warning/30 bg-warning/[0.05]", chip: "bg-warning-soft text-warning", text: "UNKNOWN", Icon: CircleHelp },
  idle: { ring: "ring-line", chip: "bg-white/[0.05] text-fg-subtle", text: "—", Icon: CircleHelp },
};

function RuleCard(props: {
  show: boolean;
  delay: number;
  group: string;
  label: string;
  expr: string;
  live?: string;
  state: Tri;
}) {
  const s = TRI_STYLE[props.state];
  return (
    <div
      className={cn(
        "rounded-xl p-3 ring-1 ring-inset transition-all duration-500",
        s.ring,
        props.show ? "translate-y-0 opacity-100" : "translate-y-1 opacity-30 saturate-0",
      )}
      style={{ transitionDelay: props.show ? `${props.delay}ms` : "0ms" }}
    >
      <div className="flex items-center justify-between gap-2">
        <span className="truncate font-mono text-[9.5px] uppercase tracking-[0.12em] text-fg-subtle">{props.group}</span>
        <span className={cn("inline-flex items-center gap-1 rounded px-1.5 py-px font-mono text-[9.5px] font-semibold", s.chip)}>
          {props.state !== "idle" && <s.Icon className="h-2.5 w-2.5" aria-hidden="true" />}
          {s.text}
        </span>
      </div>
      <div className="mt-1.5 break-words font-mono text-[12px] text-fg sm:text-[12.5px]">
        {props.label} <span className="whitespace-nowrap text-accent">{props.expr}</span>
      </div>
      <div className="mt-0.5 font-mono text-[10.5px] text-fg-subtle tabular">observed {props.live ?? "—"}</div>
    </div>
  );
}

function ExitCard(props: { show: boolean; delay: number; label: string; expr: string; state: Exit; tone: "pos" | "neg" }) {
  const hit = props.state === "hit";
  const armed = props.state === "armed";
  return (
    <div
      className={cn(
        "rounded-xl p-3 ring-1 ring-inset transition-all duration-500",
        hit
          ? props.tone === "pos"
            ? "bg-positive/[0.08] ring-positive/45"
            : "bg-negative/[0.08] ring-negative/45"
          : "ring-line",
        props.show ? "translate-y-0 opacity-100" : "translate-y-1 opacity-30 saturate-0",
      )}
      style={{ transitionDelay: props.show ? `${props.delay}ms` : "0ms" }}
    >
      <div className="flex items-center justify-between gap-2">
        <span className="font-mono text-[9.5px] uppercase tracking-[0.12em] text-fg-subtle">Exit</span>
        <span
          className={cn(
            "rounded px-1.5 py-px font-mono text-[9.5px] font-semibold",
            hit
              ? props.tone === "pos"
                ? "bg-positive-soft text-positive"
                : "bg-negative-soft text-negative"
              : armed
                ? "bg-accent-soft text-accent"
                : "bg-white/[0.05] text-fg-subtle",
          )}
        >
          {hit ? "TRIGGERED" : armed ? "ARMED" : "IDLE"}
        </span>
      </div>
      <div className="mt-1.5 break-words font-mono text-[12px] text-fg sm:text-[12.5px]">
        {props.label} <span className={"whitespace-nowrap " + (props.tone === "pos" ? "text-positive" : "text-negative")}>{props.expr}</span>
      </div>
      <div className="mt-0.5 truncate font-mono text-[10.5px] text-fg-subtle">trigger rule · not a guaranteed fill</div>
    </div>
  );
}

function Sparkline({ values }: { values: number[] }) {
  const W = 400;
  const H = 92;
  const total = TICKS.length + 1;
  const min = 98;
  const max = 108;
  const pts = values.map((v, i) => {
    const x = (i / (total - 1)) * W;
    const y = H - 6 - ((v - min) / (max - min)) * (H - 14);
    return [x, y] as const;
  });
  const line = pts.map(([x, y], i) => `${i === 0 ? "M" : "L"}${x.toFixed(1)},${y.toFixed(1)}`).join(" ");
  const last = pts[pts.length - 1];
  const area = last ? `${line} L${last[0].toFixed(1)},${H} L0,${H} Z` : "";
  const baseY = H - 6 - ((100 - min) / (max - min)) * (H - 14);
  return (
    <div className="relative rounded-xl bg-white/[0.02] px-3 pb-2 pt-2.5 shadow-[inset_0_0_0_1px_var(--color-line)]">
      <div className="mb-1 flex items-center justify-between font-mono text-[10px] uppercase tracking-[0.12em] text-fg-subtle">
        <span>virtual equity · indexed</span>
        <span>synthetic</span>
      </div>
      <svg viewBox={`0 0 ${W} ${H}`} className="h-[92px] w-full" preserveAspectRatio="none" aria-hidden="true">
        <defs>
          <linearGradient id="spark-fill" x1="0" x2="0" y1="0" y2="1">
            <stop offset="0" stopColor="#7cdcff" stopOpacity="0.28" />
            <stop offset="1" stopColor="#7cdcff" stopOpacity="0" />
          </linearGradient>
        </defs>
        <line x1="0" x2={W} y1={baseY} y2={baseY} stroke="rgb(255 255 255 / 0.12)" strokeDasharray="3 4" vectorEffect="non-scaling-stroke" />
        {area && <path d={area} fill="url(#spark-fill)" />}
        <path d={line} fill="none" stroke="#7cdcff" strokeWidth="1.75" strokeLinejoin="round" strokeLinecap="round" vectorEffect="non-scaling-stroke" />
      </svg>
      {last && (
        <span
          aria-hidden="true"
          className="pointer-events-none absolute h-2.5 w-2.5 -translate-x-1/2 -translate-y-1/2 rounded-full bg-[#e8f8ff] shadow-[0_0_0_5px_rgb(124_220_255/0.18)] transition-[left,top] duration-500"
          style={{ left: `calc(12px + (100% - 24px) * ${last[0] / W})`, top: `calc(28px + 92px * ${last[1] / H})` }}
        />
      )}
    </div>
  );
}
