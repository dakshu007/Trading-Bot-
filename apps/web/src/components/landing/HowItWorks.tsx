import { SectionHeader } from "@/components/ui/SectionHeader";
import { Reveal } from "./Reveal";

const STEPS = [
  {
    n: "01",
    title: "Describe",
    body: "Say what you want in ordinary language. The assistant asks only the questions that change the outcome and lists every assumption it makes.",
    art: <RuleTreeArt />,
  },
  {
    n: "02",
    title: "Validate",
    body: "Your idea becomes typed, editable rule cards with explicit units. The compiler rejects unknown features and contradictions before anything runs.",
    art: <ValidateArt />,
  },
  {
    n: "03",
    title: "Replay & paper",
    body: "Replay history with delay, fees, slippage and failed fills, then paper-trade with virtual funds. Every decision lands on a traceable timeline.",
    art: <TimelineArt />,
  },
  {
    n: "04",
    title: "Rehearse deployment",
    body: "Review the exact revision, budget, limits and stop options in a rehearsal. Real-money activation stays disabled until separate gates pass.",
    art: <ShieldArt />,
  },
];

export function HowItWorks() {
  return (
    <section id="how" className="relative mx-auto max-w-[1200px] px-5 py-24 sm:px-8 sm:py-32" aria-labelledby="how-title">
      <Reveal>
        <SectionHeader
          id="how-title"
          eyebrow="How it works"
          align="center"
          title={
            <>
              Four steps from a sentence
              <br className="hidden sm:block" /> to a strategy you can inspect.
            </>
          }
          description="Nothing is applied silently. Each step produces an artifact you can read, edit, compare and export."
        />
      </Reveal>

      <Reveal className="relative mt-16" threshold={0.25}>
        {/* Connector line that draws itself when the row scrolls into view (desktop) */}
        <svg
          aria-hidden="true"
          className="pointer-events-none absolute left-[12.5%] right-[12.5%] top-[46px] hidden h-4 w-[75%] lg:block"
          viewBox="0 0 900 16"
          preserveAspectRatio="none"
        >
          <defs>
            <linearGradient id="how-line" x1="0" x2="900" y1="0" y2="0" gradientUnits="userSpaceOnUse">
              <stop offset="0" stopColor="#7cdcff" stopOpacity="0.15" />
              <stop offset="0.5" stopColor="#7cdcff" stopOpacity="0.9" />
              <stop offset="1" stopColor="#7cdcff" stopOpacity="0.15" />
            </linearGradient>
          </defs>
          <path d="M0 8 H900" stroke="rgb(255 255 255 / 0.08)" strokeWidth="1" vectorEffect="non-scaling-stroke" />
          <path
            className="draw-line"
            style={{ ["--len" as string]: 900 }}
            d="M0 8 H900"
            stroke="url(#how-line)"
            strokeWidth="1.5"
            vectorEffect="non-scaling-stroke"
          />
        </svg>
        <div aria-hidden="true" className="pointer-events-none absolute left-[12.5%] right-[12.5%] top-[53px] hidden h-px overflow-hidden lg:block">
          <span className="absolute top-0 h-px w-24 animate-[travel_4.5s_linear_infinite] bg-gradient-to-r from-transparent via-white to-transparent" />
        </div>

        <ol className="grid gap-5 sm:grid-cols-2 lg:grid-cols-4">
          {STEPS.map((s, i) => (
            <Reveal as="li" key={s.n} delay={i * 120} className="relative">
              <div className="relative mx-auto mb-6 flex h-[92px] w-full items-center justify-center lg:mb-8">
                <div className="relative z-10 flex h-[92px] w-[92px] items-center justify-center rounded-2xl bg-gradient-to-b from-surface-2 to-surface shadow-[inset_0_0_0_1px_var(--color-line-strong),0_20px_40px_-20px_rgb(0_0_0/0.8)]">
                  {s.art}
                </div>
              </div>
              <div className="rounded-2xl p-1 text-center lg:px-2">
                <div className="font-mono text-[11px] tracking-[0.16em] text-accent">STEP {s.n}</div>
                <h3 className="mt-2 text-lg font-semibold tracking-tight">{s.title}</h3>
                <p className="mx-auto mt-2 max-w-[30ch] text-[14px] leading-relaxed text-fg-muted">{s.body}</p>
              </div>
            </Reveal>
          ))}
        </ol>
      </Reveal>
    </section>
  );
}

function RuleTreeArt() {
  return (
    <svg width="56" height="56" viewBox="0 0 56 56" fill="none" aria-hidden="true">
      <rect x="18" y="5" width="20" height="10" rx="3" stroke="#7cdcff" strokeWidth="1.4" />
      <path d="M28 15v7M12 22h32M12 22v6M28 22v6M44 22v6" stroke="rgb(255 255 255 / 0.35)" strokeWidth="1.2" />
      <rect x="4" y="28" width="16" height="9" rx="2.5" fill="rgb(62 207 142 / 0.15)" stroke="#3ecf8e" strokeWidth="1.2" />
      <rect x="20" y="28" width="16" height="9" rx="2.5" fill="rgb(62 207 142 / 0.15)" stroke="#3ecf8e" strokeWidth="1.2" />
      <rect x="36" y="28" width="16" height="9" rx="2.5" fill="rgb(245 181 68 / 0.14)" stroke="#f5b544" strokeWidth="1.2" />
      <path d="M8 45h40M8 50h26" stroke="rgb(255 255 255 / 0.18)" strokeWidth="1.6" strokeLinecap="round" />
    </svg>
  );
}

function ValidateArt() {
  return (
    <svg width="56" height="56" viewBox="0 0 56 56" fill="none" aria-hidden="true">
      <rect x="7" y="7" width="42" height="42" rx="8" stroke="rgb(255 255 255 / 0.25)" strokeWidth="1.2" />
      <path d="M14 18h16M14 25h24M14 32h12" stroke="rgb(255 255 255 / 0.3)" strokeWidth="1.6" strokeLinecap="round" />
      <circle cx="40" cy="38" r="9" fill="#0d0f12" stroke="#7cdcff" strokeWidth="1.4" />
      <path d="m36 38 3 3 5-6" stroke="#7cdcff" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

function TimelineArt() {
  return (
    <svg width="56" height="56" viewBox="0 0 56 56" fill="none" aria-hidden="true">
      <path d="M5 38 14 30l7 5 10-13 8 6 12-14" stroke="#7cdcff" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
      <path d="M5 38 14 30l7 5 10-13 8 6 12-14V50H5Z" fill="url(#tl-fill)" />
      <defs>
        <linearGradient id="tl-fill" x1="0" x2="0" y1="10" y2="50" gradientUnits="userSpaceOnUse">
          <stop stopColor="#7cdcff" stopOpacity="0.25" />
          <stop offset="1" stopColor="#7cdcff" stopOpacity="0" />
        </linearGradient>
      </defs>
      <circle cx="21" cy="35" r="2.4" fill="#3ecf8e" />
      <circle cx="39" cy="28" r="2.4" fill="#f2555a" />
      <path d="M5 50h46" stroke="rgb(255 255 255 / 0.2)" strokeWidth="1.2" />
    </svg>
  );
}

function ShieldArt() {
  return (
    <svg width="56" height="56" viewBox="0 0 56 56" fill="none" aria-hidden="true">
      <path
        d="M28 6 46 12v14c0 11-7.6 19.4-18 24-10.4-4.6-18-13-18-24V12L28 6Z"
        fill="rgb(124 220 255 / 0.08)"
        stroke="#7cdcff"
        strokeWidth="1.4"
        strokeLinejoin="round"
      />
      <rect x="21" y="25" width="14" height="11" rx="2.5" stroke="rgb(255 255 255 / 0.6)" strokeWidth="1.3" />
      <path d="M24 25v-3a4 4 0 0 1 8 0v3" stroke="rgb(255 255 255 / 0.6)" strokeWidth="1.3" />
    </svg>
  );
}
