import { ExternalLink, Terminal } from "lucide-react";
import { ButtonLink } from "@/components/ui/Button";
import { SectionHeader } from "@/components/ui/SectionHeader";
import { REPO_URL } from "@/lib/site";
import { Reveal } from "./Reveal";

const STEPS = [
  { cmd: `git clone ${REPO_URL}.git`, note: "Get the code" },
  { cmd: "cd Trading-Bot- && pnpm install", note: "Install the web dependencies" },
  { cmd: "pnpm dev", note: "Build the Rust engine and start the API and the studio" },
];

/** Shown only on the static (GitHub Pages) build, where the engine is not running. */
export function RunLocally() {
  return (
    <section id="run-locally" className="mx-auto max-w-[1200px] scroll-mt-24 px-5 pb-24 sm:px-8" aria-labelledby="run-title">
      <Reveal>
        <SectionHeader
          id="run-title"
          eyebrow="Try the studio"
          title="This page is a static preview. The studio runs on your machine."
          description="Strategy building, replays and paper sessions need the deterministic Rust engine, which a static host cannot run. Locally it needs no account, API key or wallet: Rust, Node 22 and pnpm are enough. Then open http://localhost:3000."
        />
        <div className="mt-10 overflow-hidden rounded-2xl bg-surface ring-1 ring-inset ring-line">
          <div className="flex items-center gap-2 border-b border-line px-4 py-3 text-[12px] text-fg-subtle">
            <Terminal className="h-3.5 w-3.5" aria-hidden="true" /> Terminal
          </div>
          <ol className="divide-y divide-line">
            {STEPS.map((s, i) => (
              <li key={s.cmd} className="flex flex-col gap-1 px-4 py-3.5 sm:flex-row sm:items-center sm:justify-between">
                <code className="font-mono text-[13.5px] text-fg">
                  <span className="mr-3 select-none text-fg-subtle">{i + 1}</span>
                  {s.cmd}
                </code>
                <span className="text-[12.5px] text-fg-muted sm:text-right">{s.note}</span>
              </li>
            ))}
          </ol>
        </div>
        <div className="mt-6">
          <ButtonLink href={REPO_URL} variant="secondary" size="lg" target="_blank" rel="noopener noreferrer">
            <ExternalLink className="h-4 w-4" aria-hidden="true" /> View the code on GitHub
          </ButtonLink>
        </div>
      </Reveal>
    </section>
  );
}
