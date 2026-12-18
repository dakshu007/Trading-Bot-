import { ArrowRight, PlayCircle } from "lucide-react";
import { ButtonLink } from "@/components/ui/Button";
import { appHref } from "@/lib/site";
import { brand } from "@/lib/brand";
import { Backdrop } from "./Backdrop";
import { HeroTerminal } from "./HeroTerminal";

export function Hero() {
  return (
    <section className="relative isolate overflow-hidden" aria-labelledby="hero-title">
      <Backdrop />
      <div className="relative mx-auto max-w-[1200px] px-5 pb-20 pt-16 sm:px-8 sm:pb-28 sm:pt-24">
        <div className="mx-auto max-w-4xl text-center">
          <a
            href="#safety"
            className="group mx-auto inline-flex items-center gap-2.5 rounded-full bg-white/[0.04] py-1 pl-1 pr-3.5 text-[12.5px] text-fg-muted shadow-[inset_0_0_0_1px_var(--color-line-strong)] backdrop-blur transition-colors hover:text-fg animate-fade-up"
          >
            <span className="rounded-full bg-accent-soft px-2 py-0.5 font-mono text-[10.5px] font-semibold uppercase tracking-[0.1em] text-accent ring-1 ring-inset ring-accent/25">
              Demo build
            </span>
            <span className="sm:hidden">Paper &amp; replay · real trading off</span>
            <span className="hidden sm:inline">Solana spot · paper &amp; replay · real trading off</span>
            <ArrowRight className="h-3.5 w-3.5 transition-transform group-hover:translate-x-0.5" aria-hidden="true" />
          </a>

          <h1
            id="hero-title"
            className="mt-7 text-balance text-[37px] font-semibold leading-[1.04] tracking-[-0.035em] min-[400px]:text-[40px] sm:text-[64px] lg:text-[80px] animate-fade-up [animation-delay:80ms]"
          >
            <span className="text-gradient">Your trading idea,</span>
            <br />
            <span className="text-accent-gradient">as rules you can test.</span>
          </h1>

          <p className="mx-auto mt-6 max-w-2xl text-pretty text-[16.5px] leading-relaxed text-fg-muted sm:text-lg animate-fade-up [animation-delay:160ms]">
            Describe a strategy in plain words. {brand.name} turns it into explicit, editable rules, replays them on a
            deterministic engine and paper-trades them — while an independent risk engine keeps veto power over every
            order.
          </p>

          <div className="mt-9 flex flex-col items-center justify-center gap-3 sm:flex-row animate-fade-up [animation-delay:240ms]">
            <ButtonLink href={appHref("/studio")} size="lg" className="w-full sm:w-auto">
              Build a strategy <ArrowRight className="h-4 w-4" aria-hidden="true" />
            </ButtonLink>
            <ButtonLink href="#demo" variant="secondary" size="lg" className="w-full sm:w-auto">
              <PlayCircle className="h-4 w-4 text-accent" aria-hidden="true" /> Watch it work
            </ButtonLink>
          </div>
          <p className="mt-4 text-[12.5px] text-fg-subtle animate-fade-up [animation-delay:300ms]">
            No API key, wallet or deposit required. Runs entirely on synthetic demo data.
          </p>
        </div>

        <div id="demo" className="relative mx-auto mt-16 max-w-[1080px] sm:mt-20 animate-fade-up [animation-delay:380ms]">
          <HeroTerminal />
        </div>
      </div>
    </section>
  );
}
