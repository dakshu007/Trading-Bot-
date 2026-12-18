import { ArrowUpRight } from "lucide-react";
import Link from "next/link";
import { appHref } from "@/lib/site";
import { Reveal } from "./Reveal";

/** Closing panel: a quieter echo of the hero — the same beam, frame and button bar. */
export function FinalCta() {
  const studio = appHref("/studio");
  const cell =
    "group relative flex h-14 items-center justify-between gap-4 overflow-hidden px-5 text-[14px] font-medium outline-offset-[-3px] transition-colors duration-300 sm:h-[60px] sm:px-7";
  const arrow = (
    <ArrowUpRight
      className="relative h-4 w-4 transition-transform duration-300 group-hover:-translate-y-0.5 group-hover:translate-x-0.5"
      aria-hidden="true"
    />
  );
  const studioInner = (
    <>
      <span
        aria-hidden="true"
        className="absolute inset-0 bg-[linear-gradient(90deg,#120c09_0%,#1c0f08_28%,#ff5a14_58%,#ff8a3d_66%,#1a0e08_90%)] bg-[length:180%_100%] bg-[position:30%_0] transition-[background-position] duration-700 ease-out group-hover:bg-[position:0%_0]"
      />
      <span className="relative">Build a strategy</span>
      {arrow}
    </>
  );
  return (
    <section className="relative mx-auto max-w-[1200px] px-5 pb-24 sm:px-8 sm:pb-32" aria-labelledby="cta-title">
      <Reveal>
        <div className="relative isolate overflow-hidden rounded-[22px] bg-[#050404] ring-1 ring-inset ring-white/[0.09] shadow-[0_40px_120px_-40px_rgb(255_86_18/0.4)]">
          {/* beam */}
          <div aria-hidden="true" className="absolute inset-0 -z-10">
            <div className="absolute left-1/2 top-0 h-full w-[70%] -translate-x-1/2 bg-[radial-gradient(50%_60%_at_50%_0%,rgb(255_96_28/0.32),transparent_75%)]" />
            <div className="absolute left-1/2 top-0 h-[78%] w-[150px] -translate-x-1/2 bg-[linear-gradient(90deg,transparent,rgb(255_80_20/0.25)_25%,rgb(255_150_90/0.7)_46%,rgb(255_226_200/0.9)_50%,rgb(255_150_90/0.7)_54%,rgb(255_80_20/0.25)_75%,transparent)] blur-[6px] [mask-image:linear-gradient(180deg,#000_0%,#000_55%,transparent_100%)]" />
            <div className="absolute inset-0 bg-[radial-gradient(70%_55%_at_50%_100%,rgb(5_4_4/0.95),transparent)]" />
          </div>
          <div className="px-6 pb-16 pt-24 text-center sm:px-12 sm:pb-20 sm:pt-32">
            <h2
              id="cta-title"
              className="hero-display mx-auto max-w-4xl text-balance text-[44px] leading-[0.95] text-white sm:text-[72px]"
            >
              Test the idea
              <br />
              <span className="bg-[linear-gradient(90deg,#8f8780,#b3aaa2_55%,#ffb07a)] bg-clip-text text-transparent">
                before it touches money.
              </span>
            </h2>
            <p className="mx-auto mt-6 max-w-xl text-pretty text-[15.5px] leading-relaxed text-white/70">
              Describe a strategy, read the rules it becomes, and watch it replay on synthetic data in minutes. No
              account, key or wallet.
            </p>
          </div>
          <div className="grid grid-cols-1 border-t border-white/[0.09] sm:grid-cols-2">
            {studio.startsWith("/") ? (
              <Link href={studio} className={cell + " text-white"}>
                {studioInner}
              </Link>
            ) : (
              <a href={studio} className={cell + " text-white"}>
                {studioInner}
              </a>
            )}
            <a href="#how" className={cell + " bg-[#f4f1ee] text-[#0b0908] hover:bg-white"}>
              <span className="relative">How it works</span>
              {arrow}
            </a>
          </div>
        </div>
      </Reveal>
    </section>
  );
}
