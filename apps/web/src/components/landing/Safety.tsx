import { CircleStop, Hand, OctagonX, PauseCircle, ShieldCheck } from "lucide-react";
import { SectionHeader } from "@/components/ui/SectionHeader";
import { cn } from "@/lib/cn";
import { Reveal } from "./Reveal";

const LAYERS = [
  { who: "The AI", verb: "proposes", detail: "Drafts rules, asks questions, lists assumptions. Cannot deploy, sign or override limits.", tone: "text-fg-muted", ring: "ring-line-strong" },
  { who: "The engine", verb: "decides", detail: "Deterministic, typed rule evaluation. Same evaluator for replay, paper and live.", tone: "text-fg", ring: "ring-accent/25" },
  { who: "The risk engine", verb: "vetoes", detail: "Budget, exposure, drawdown, slippage, staleness, cooldown. Denials carry a reason code.", tone: "text-accent", ring: "ring-accent/45" },
  { who: "You", verb: "authorize", detail: "Real-money activity requires your explicit review and authorization. Off by default.", tone: "text-fg", ring: "ring-positive/40" },
];

const STOPS = [
  { icon: PauseCircle, name: "Pause entries", body: "Stops new exposure; authorized protective exits continue." },
  { icon: CircleStop, name: "Stop strategy", body: "Halts normal evaluation and shows unresolved orders and positions." },
  { icon: OctagonX, name: "Emergency stop", body: "Blocks new orders across the workspace — durable, server-side, survives restarts." },
  { icon: Hand, name: "Request closure", body: "A separate, reviewed action with quote, fees and slippage. Not the same as stop." },
];

export function Safety() {
  return (
    <section id="safety" className="relative overflow-hidden border-y border-line bg-bg-elevated/50" aria-labelledby="safety-title">
      <div aria-hidden="true" className="pointer-events-none absolute right-[-200px] top-1/2 h-[600px] w-[600px] -translate-y-1/2 rounded-full bg-[radial-gradient(closest-side,rgb(124_220_255/0.07),transparent)]" />
      <div className="relative mx-auto grid max-w-[1200px] grid-cols-1 gap-14 px-5 py-24 sm:px-8 sm:py-32 lg:grid-cols-[1fr_1.05fr] lg:gap-20">
        <div>
          <Reveal>
            <SectionHeader
              id="safety-title"
              eyebrow="Safety model"
              title={
                <>
                  The AI proposes.
                  <br />
                  The engine decides.
                  <br />
                  <span className="text-accent-gradient">The risk engine vetoes.</span>
                  <br />
                  You authorize.
                </>
              }
              description="Language models never sit between a market event and an order. Risk controls and explanations are first-class features — not decoration."
            />
          </Reveal>

          <Reveal delay={100}>
            <ul className="mt-10 grid gap-3 sm:grid-cols-2">
              {STOPS.map(({ icon: Icon, name, body }) => (
                <li key={name} className="rounded-xl bg-surface/70 p-4 ring-1 ring-inset ring-line">
                  <div className="flex items-center gap-2 text-[13.5px] font-semibold">
                    <Icon className={cn("h-4 w-4", name === "Emergency stop" ? "text-negative" : "text-accent")} aria-hidden="true" />
                    {name}
                  </div>
                  <p className="mt-1.5 text-[13px] leading-relaxed text-fg-muted">{body}</p>
                </li>
              ))}
            </ul>
          </Reveal>

          <Reveal delay={160}>
            <div className="mt-6 flex gap-3 rounded-xl bg-warning-soft/50 p-4 text-[13px] leading-relaxed text-fg-muted ring-1 ring-inset ring-warning/25">
              <ShieldCheck className="mt-0.5 h-4 w-4 shrink-0 text-warning" aria-hidden="true" />
              <p>
                <span className="font-medium text-fg">Real-money trading is disabled by default.</span> A passing test
                suite is not an authorization to trade, and paper or replay results do not prove live profitability.
              </p>
            </div>
          </Reveal>
        </div>

        {/* Stacked layers diagram */}
        <Reveal className="relative flex items-center" threshold={0.3}>
          <ol className="relative w-full space-y-0" aria-label="Four layers of control, from proposal to authorization">
            {LAYERS.map((l, i) => (
              <li
                key={l.who}
                className="relative pl-[calc(var(--i)*var(--step))] pr-[calc(var(--j)*var(--step))] [--step:6px] sm:[--step:18px]"
                style={{ ["--i" as string]: i, ["--j" as string]: LAYERS.length - 1 - i }}
              >
                <div
                  className={cn(
                    "relative rounded-2xl bg-gradient-to-b from-surface-2 to-surface p-5 ring-1 ring-inset shadow-[0_24px_48px_-24px_rgb(0_0_0/0.9)]",
                    l.ring,
                    i > 0 && "-mt-2",
                  )}
                  style={{ zIndex: i + 1 }}
                >
                  <div className="flex items-baseline justify-between gap-4">
                    <div className="flex items-baseline gap-3">
                      <span className="font-mono text-[11px] text-fg-subtle">L{i + 1}</span>
                      <span className="text-[19px] font-semibold tracking-tight">
                        {l.who} <span className={cn("font-semibold", l.tone)}>{l.verb}.</span>
                      </span>
                    </div>
                    {i === 2 && (
                      <span className="rounded-full bg-accent-soft px-2 py-0.5 font-mono text-[10px] font-semibold uppercase tracking-[0.1em] text-accent ring-1 ring-inset ring-accent/30">
                        veto
                      </span>
                    )}
                  </div>
                  <p className="mt-1.5 pl-[30px] text-[13.5px] leading-relaxed text-fg-muted">{l.detail}</p>
                </div>
              </li>
            ))}
          </ol>
        </Reveal>
      </div>
    </section>
  );
}
