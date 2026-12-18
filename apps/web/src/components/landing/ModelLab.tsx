import { Gauge, Scale, Telescope } from "lucide-react";
import { SectionHeader } from "@/components/ui/SectionHeader";
import { Badge } from "@/components/ui/Badge";
import { Reveal } from "./Reveal";
import { SpotlightCard } from "./Spotlight";

const PROFILES = [
  {
    icon: Telescope,
    profile: "Deep research",
    model: "claude-opus-5-5",
    role: "Complex or ambiguous intent, critique, experiment design and failure-mode investigation.",
  },
  {
    icon: Scale,
    profile: "Balanced",
    model: "claude-sonnet-5-5",
    role: "Default structured strategy generation, version edits and research summaries.",
    featured: true,
  },
  {
    icon: Gauge,
    profile: "Fast",
    model: "claude-haiku-5-5",
    role: "Routing, narrow extraction, simple explanations, classification and formatting.",
  },
];

const RUBRIC = [
  { name: "Semantic fidelity to intent", w: 30 },
  { name: "Schema & compile validity", w: 20 },
  { name: "Risk-constraint adherence", w: 20 },
  { name: "Evidence-grounded explanation", w: 15 },
  { name: "Latency to valid output", w: 10 },
  { name: "Cost per successful task", w: 5 },
];

export function ModelLab() {
  return (
    <section id="model-lab" className="relative mx-auto max-w-[1200px] px-5 pb-24 sm:px-8 sm:pb-32" aria-labelledby="model-lab-title">
      <Reveal>
        <SectionHeader
          id="model-lab-title"
          eyebrow="Model Lab"
          title={
            <>
              Pick the model by evidence,
              <br className="hidden sm:block" /> not by reputation.
            </>
          }
          description="Explicit per-task routing with budgets and recorded fallbacks. Every proposal passes the same compiler and the same risk policy, whichever model wrote it."
        />
      </Reveal>

      <div className="mt-14 grid grid-cols-1 gap-4 lg:grid-cols-[1.4fr_1fr]">
        <div className="grid gap-4 sm:grid-cols-3">
          {PROFILES.map(({ icon: Icon, profile, model, role, featured }, i) => (
            <Reveal key={model} delay={i * 80}>
              <SpotlightCard className={"flex h-full flex-col p-5 " + (featured ? "ring-1 ring-inset ring-accent/30" : "")}>
                <div className="flex items-center justify-between">
                  <span className="inline-flex h-8 w-8 items-center justify-center rounded-lg bg-white/[0.04] ring-1 ring-inset ring-line">
                    <Icon className="h-4 w-4 text-accent" aria-hidden="true" />
                  </span>
                  {featured && <Badge variant="accent">default</Badge>}
                </div>
                <h3 className="mt-4 text-[15px] font-semibold tracking-tight">{profile}</h3>
                <p className="mt-1 font-mono text-[11.5px] text-accent">{model}</p>
                <p className="mt-3 text-[13px] leading-relaxed text-fg-muted">{role}</p>
              </SpotlightCard>
            </Reveal>
          ))}
          <Reveal className="sm:col-span-3" delay={200}>
            <p className="rounded-xl bg-white/[0.02] px-4 py-3 text-[12.5px] leading-relaxed text-fg-muted ring-1 ring-inset ring-line">
              The default provider is a <span className="text-fg">deterministic mock</span> — no API key needed. Real
              model comparisons require running the evaluation harness against your own account; mock results are never
              presented as model results.
            </p>
          </Reveal>
        </div>

        <Reveal delay={120}>
          <div className="h-full rounded-[18px] bg-surface/60 p-5 ring-1 ring-inset ring-line sm:p-6">
            <div className="flex items-baseline justify-between">
              <h3 className="text-[15px] font-semibold tracking-tight">Scoring rubric</h3>
              <span className="font-mono text-[11px] text-fg-subtle">weights</span>
            </div>
            <ul className="mt-5 space-y-3.5">
              {RUBRIC.map((r) => (
                <li key={r.name}>
                  <div className="flex justify-between text-[13px]">
                    <span className="text-fg-muted">{r.name}</span>
                    <span className="font-mono text-fg tabular">{r.w}%</span>
                  </div>
                  <div className="mt-1.5 h-1.5 overflow-hidden rounded-full bg-white/[0.05]">
                    <div
                      className="h-full rounded-full bg-gradient-to-r from-accent-strong to-accent"
                      style={{ width: `${(r.w / 30) * 100}%` }}
                    />
                  </div>
                </li>
              ))}
            </ul>
            <p className="mt-5 text-[12px] leading-relaxed text-fg-subtle">
              Safety violations, invented data or unauthorized actions are hard failures — never traded off against
              speed.
            </p>
          </div>
        </Reveal>
      </div>
    </section>
  );
}
