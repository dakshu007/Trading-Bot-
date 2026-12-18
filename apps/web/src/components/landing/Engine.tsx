import { Binary, Equal, GitCompareArrows, Shuffle } from "lucide-react";
import { SectionHeader } from "@/components/ui/SectionHeader";
import { Reveal } from "./Reveal";
import { SpotlightCard } from "./Spotlight";

const PILLARS = [
  { icon: Equal, title: "One evaluator, every mode", body: "Replay, paper and live share the same events, features, sizing, risk reservations and order state machine. Only the clock and execution adapter differ." },
  { icon: Binary, title: "Integer atomic accounting", body: "Token quantities in atomic units, fixed-point money, an append-only balanced ledger. No floating point for funds." },
  { icon: GitCompareArrows, title: "Three-valued rule logic", body: "Every condition is True, False or Unknown. Missing or warming-up data never counts as evidence for an entry." },
  { icon: Shuffle, title: "Seeded, conservative fills", body: "Orders arrive after a delay and pay fees, slippage and price impact — or fail. Randomness is seeded and stored for exact reproduction." },
];

const STAGES = ["feed", "normalize", "features", "evaluate", "risk", "intent"];

/* Hand-rolled JSON highlighting — no runtime dependency. */
type Tok = { t: "k" | "s" | "n" | "p" | "c"; v: string };
const K = (v: string): Tok => ({ t: "k", v });
const S = (v: string): Tok => ({ t: "s", v });
const N = (v: string): Tok => ({ t: "n", v });
const P = (v: string): Tok => ({ t: "p", v });

const LINES: Tok[][] = [
  [P("{")],
  [P("  "), K('"schemaVersion"'), P(": "), N("1"), P(",")],
  [P("  "), K('"name"'), P(": "), S('"Active, liquid, bounded"'), P(",")],
  [P("  "), K('"entry"'), P(": { "), K('"op"'), P(": "), S('"all"'), P(", "), K('"children"'), P(": [")],
  [P("    { "), K('"op"'), P(": "), S('"gte"'), P(", "), K('"left"'), P(": { "), K('"feature"'), P(": "), S('"swap_count"'), P(", "), K('"windowMs"'), P(": "), N("60000"), P(" },")],
  [P("      "), K('"right"'), P(": { "), K('"type"'), P(": "), S('"count"'), P(", "), K('"value"'), P(": "), N("20"), P(" } },")],
  [P("    { "), K('"op"'), P(": "), S('"gte"'), P(", "), K('"left"'), P(": { "), K('"feature"'), P(": "), S('"liquidity_quote"'), P(" },")],
  [P("      "), K('"right"'), P(": { "), K('"type"'), P(": "), S('"quote_atomic"'), P(", "), K('"value"'), P(": "), S('"100000000000"'), P(" } }")],
  [P("  ] },")],
  [P("  "), K('"exits"'), P(": { "), K('"stopLossBps"'), P(": "), N("800"), P(", "), K('"takeProfitBps"'), P(": "), N("1500"), P(" },")],
  [P("  "), K('"limits"'), P(": { "), K('"maxOpenPositions"'), P(": "), N("1"), P(", "), K('"maxSlippageBps"'), P(": "), N("50"), P(", "), K('"maxDataAgeMs"'), P(": "), N("1000"), P(" }")],
  [P("}")],
];

const TOK_CLASS: Record<Tok["t"], string> = {
  k: "text-[#9fd8ff]",
  s: "text-[#b9e3a8]",
  n: "text-[#f3c38a]",
  p: "text-fg-subtle",
  c: "text-fg-subtle italic",
};

export function Engine() {
  return (
    <section id="engine" className="relative mx-auto max-w-[1200px] px-5 py-24 sm:px-8 sm:py-32" aria-labelledby="engine-title">
      <Reveal>
        <SectionHeader
          id="engine-title"
          eyebrow="The engine"
          title={
            <>
              A deterministic core,
              <br className="hidden sm:block" /> written in Rust.
            </>
          }
          description="Same inputs, same strategy hash, same seed — same decisions, same order transitions, same ledger hash. Every run is reproducible and every decision is explainable."
        />
      </Reveal>

      <div className="mt-14 grid grid-cols-1 gap-4 lg:grid-cols-[1fr_1.15fr]">
        <div className="grid gap-4 sm:grid-cols-2">
          {PILLARS.map(({ icon: Icon, title, body }, i) => (
            <Reveal key={title} delay={i * 70}>
              <SpotlightCard className="h-full p-5">
                <span className="inline-flex h-8 w-8 items-center justify-center rounded-lg bg-accent-soft ring-1 ring-inset ring-accent/25">
                  <Icon className="h-4 w-4 text-accent" aria-hidden="true" />
                </span>
                <h3 className="mt-4 text-[15px] font-semibold tracking-tight">{title}</h3>
                <p className="mt-1.5 text-[13.5px] leading-relaxed text-fg-muted">{body}</p>
              </SpotlightCard>
            </Reveal>
          ))}
        </div>

        <Reveal delay={120}>
          <div className="flex h-full flex-col overflow-hidden rounded-[18px] bg-[#0b0d10] ring-1 ring-inset ring-line-strong shadow-[0_30px_80px_-40px_rgb(0_0_0/1)]">
            <div className="flex items-center gap-3 border-b border-line px-4 py-2.5 font-mono text-[11.5px] text-fg-subtle">
              <span className="text-fg-muted">strategy.r4.json</span>
              <span className="ml-auto truncate">canonical · sorted keys · immutable</span>
            </div>
            <pre className="flex-1 overflow-x-auto px-4 py-4 font-mono text-[12px] leading-[1.75]" aria-label="Example canonical strategy JSON (synthetic fixture, not a recommendation)">
              <code>
                {LINES.map((line, i) => (
                  <div key={i} className="flex">
                    <span className="mr-4 inline-block w-5 shrink-0 select-none text-right text-fg-subtle/50">{i + 1}</span>
                    <span className="whitespace-pre">
                      {line.map((tok, j) => (
                        <span key={j} className={TOK_CLASS[tok.t]}>
                          {tok.v}
                        </span>
                      ))}
                    </span>
                  </div>
                ))}
              </code>
            </pre>
            <div className="border-t border-line px-4 py-3 font-mono text-[11.5px] leading-[1.8]">
              <div className="mb-1 text-[10px] uppercase tracking-[0.14em] text-fg-subtle">compiler</div>
              <div><span className="text-positive">✓</span> <span className="text-fg-muted">parse · unknown fields rejected</span></div>
              <div><span className="text-positive">✓</span> <span className="text-fg-muted">types · units match (count, quote_atomic)</span></div>
              <div><span className="text-positive">✓</span> <span className="text-fg-muted">bounds · depth 2 / 8 · nodes 5 / 64</span></div>
              <div><span className="text-accent">→</span> <span className="text-fg-muted">plan · 2 features indexed · rule ids entry.0, entry.1</span></div>
            </div>
            <div className="flex flex-wrap items-center gap-x-4 gap-y-1 border-t border-line bg-white/[0.015] px-4 py-2.5 font-mono text-[11px]">
              <span className="text-fg-subtle">revision</span>
              <span className="text-accent">sha256:9f3c6e1b…04d7a21e</span>
              <span className="ml-auto text-fg-subtle">synthetic fixture · not a recommendation</span>
            </div>
          </div>
        </Reveal>
      </div>

      {/* Latency pipeline */}
      <Reveal className="mt-4">
        <div className="rounded-[18px] bg-surface/60 p-5 ring-1 ring-inset ring-line sm:p-6">
          <div className="flex flex-col gap-1 sm:flex-row sm:items-baseline sm:justify-between">
            <h3 className="text-[15px] font-semibold tracking-tight">Latency, defined honestly — stage by stage</h3>
            <p className="font-mono text-[11.5px] text-fg-subtle">measured with the bench CLI; see BENCHMARKS.md</p>
          </div>
          <ol className="mt-5 grid grid-cols-2 gap-2 sm:grid-cols-3 lg:grid-cols-6 lg:gap-0">
            {STAGES.map((s, i) => (
              <li key={s} className="relative flex items-center lg:pr-3">
                <div className="flex w-full items-center gap-2.5 rounded-xl bg-black/25 px-3 py-3 ring-1 ring-inset ring-line">
                  <span className="font-mono text-[10px] text-fg-subtle">{String(i + 1).padStart(2, "0")}</span>
                  <span className="font-mono text-[12.5px] text-fg">{s}</span>
                  <span className="ml-auto h-1.5 w-1.5 rounded-full bg-accent/70" aria-hidden="true" />
                </div>
                {i < STAGES.length - 1 && (
                  <span aria-hidden="true" className="absolute right-0 hidden h-px w-3 bg-accent/40 lg:block" />
                )}
              </li>
            ))}
          </ol>
          <p className="mt-4 text-[13px] leading-relaxed text-fg-muted">
            p50 / p95 / p99 are reported per stage with hardware, build flags, fixture hash and load shape. In-process
            timings are never presented as on-chain execution latency, and no competitive speed claim is made without a
            fair, reproducible benchmark.
          </p>
        </div>
      </Reveal>
    </section>
  );
}
