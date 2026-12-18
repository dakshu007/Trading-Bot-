import { ArrowRight } from "lucide-react";
import { ButtonLink } from "@/components/ui/Button";
import { appHref } from "@/lib/site";
import { Reveal } from "./Reveal";

export function FinalCta() {
  return (
    <section className="relative mx-auto max-w-[1200px] px-5 pb-24 sm:px-8 sm:pb-32" aria-labelledby="cta-title">
      <Reveal>
        <div className="relative isolate overflow-hidden rounded-[28px] px-6 py-16 text-center ring-1 ring-inset ring-line-strong sm:px-12 sm:py-24">
          <div aria-hidden="true" className="absolute inset-0 -z-10 bg-[radial-gradient(80%_120%_at_50%_0%,rgb(124_220_255/0.16),transparent_60%),linear-gradient(180deg,#121519,#0b0d10)]" />
          <div aria-hidden="true" className="absolute inset-0 -z-10 bg-grid opacity-60 [mask-image:radial-gradient(ellipse_60%_70%_at_50%_0%,#000,transparent)]" />
          <h2 id="cta-title" className="mx-auto max-w-3xl text-balance text-[34px] font-semibold leading-[1.05] tracking-[-0.03em] sm:text-[52px]">
            <span className="text-gradient">Test the idea</span>{" "}
            <span className="text-accent-gradient">before it touches money.</span>
          </h2>
          <p className="mx-auto mt-5 max-w-xl text-pretty text-[16px] leading-relaxed text-fg-muted">
            Open the studio, describe a strategy, and watch it replay on synthetic data in minutes. No account, key or
            wallet.
          </p>
          <div className="mt-9 flex flex-col items-center justify-center gap-3 sm:flex-row">
            <ButtonLink href={appHref("/studio")} size="lg">
              Open the studio <ArrowRight className="h-4 w-4" aria-hidden="true" />
            </ButtonLink>
            <ButtonLink href="#how" variant="secondary" size="lg">
              How it works
            </ButtonLink>
          </div>
        </div>
      </Reveal>
    </section>
  );
}
