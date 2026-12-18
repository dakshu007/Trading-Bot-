import { FileSearch, KeyRound, Lock, Repeat2, ShieldAlert } from "lucide-react";

const FACTS = [
  { icon: KeyRound, label: "No API key or wallet needed" },
  { icon: Lock, label: "Real trading off by default" },
  { icon: Repeat2, label: "Deterministic replay" },
  { icon: ShieldAlert, label: "Risk engine veto" },
  { icon: FileSearch, label: "Every decision traced" },
];

export function TrustStrip() {
  return (
    <section aria-label="Product guarantees" className="border-y border-line bg-bg-elevated/60">
      <ul className="mx-auto grid max-w-[1200px] grid-cols-2 gap-px px-5 sm:px-8 md:grid-cols-5">
        {FACTS.map(({ icon: Icon, label }, i) => (
          <li
            key={label}
            className={
              "flex items-center gap-3 py-5 text-[13px] font-medium text-fg-muted md:justify-center " +
              (i === FACTS.length - 1 ? "col-span-2 md:col-span-1" : "")
            }
          >
            <span className="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-white/[0.04] shadow-[inset_0_0_0_1px_var(--color-line)]">
              <Icon className="h-3.5 w-3.5 text-accent" aria-hidden="true" />
            </span>
            {label}
          </li>
        ))}
      </ul>
    </section>
  );
}
