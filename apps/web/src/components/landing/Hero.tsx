import { ArrowUpRight } from "lucide-react";
import Link from "next/link";
import { appHref } from "@/lib/site";
import { cn } from "@/lib/cn";
import { EmberScene } from "./EmberScene";

function CtaCell({
  href,
  children,
  tone,
}: {
  href: string;
  children: React.ReactNode;
  tone: "ember" | "light" | "dark";
}) {
  const internal = href.startsWith("/");
  const cls = cn(
    "group relative flex h-14 items-center justify-between gap-4 overflow-hidden px-5 text-[14px] font-medium tracking-[-0.005em] outline-offset-[-3px] transition-colors duration-300 sm:h-[60px] sm:px-7",
    tone === "ember" && "text-white",
    tone === "light" && "bg-[#f4f1ee] text-[#0b0908] hover:bg-white",
    tone === "dark" && "bg-[#070606] text-white hover:bg-[#121010]",
  );
  const inner = (
    <>
      {tone === "ember" && (
        <span
          aria-hidden="true"
          className="absolute inset-0 -z-0 bg-[linear-gradient(90deg,#120c09_0%,#1c0f08_28%,#ff5a14_58%,#ff8a3d_66%,#1a0e08_90%)] bg-[length:180%_100%] bg-[position:30%_0] transition-[background-position] duration-700 ease-out group-hover:bg-[position:0%_0]"
        />
      )}
      <span className="relative">{children}</span>
      <ArrowUpRight
        className="relative h-4 w-4 transition-transform duration-300 group-hover:-translate-y-0.5 group-hover:translate-x-0.5"
        aria-hidden="true"
      />
    </>
  );
  return internal ? (
    <Link href={href} className={cls}>
      {inner}
    </Link>
  ) : (
    <a href={href} className={cls}>
      {inner}
    </a>
  );
}

export function Hero() {
  return (
    <section aria-labelledby="hero-title" className="relative px-2 pt-2 sm:px-3 sm:pt-3">
      {/* ambient ember wash behind the frame */}
      <div
        aria-hidden="true"
        className="pointer-events-none absolute inset-x-0 top-0 h-[85vh] bg-[radial-gradient(55%_70%_at_55%_0%,rgb(255_92_20/0.34),transparent_70%)]"
      />
      <div className="relative isolate flex min-h-[max(700px,calc(100svh-16px))] flex-col overflow-hidden rounded-[18px] bg-[#050404] shadow-[0_40px_140px_-30px_rgb(255_86_18/0.45)] ring-1 ring-inset ring-white/[0.09] sm:min-h-[max(720px,calc(100svh-24px))] sm:rounded-[22px]">
        <EmberScene className="absolute inset-0 -z-10 h-full w-full" anchorId="hero-stage" />
        {/* legibility: darken behind the headline and the bottom copy */}
        <div
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 -z-10 bg-[linear-gradient(90deg,rgb(5_4_4/0.72)_0%,rgb(5_4_4/0.25)_38%,transparent_55%),linear-gradient(0deg,rgb(5_4_4/0.92)_0%,rgb(5_4_4/0.55)_20%,transparent_42%)]"
        />
        <div
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 -z-10 opacity-[0.16] mix-blend-overlay [background-image:url('data:image/svg+xml;utf8,<svg xmlns=%22http://www.w3.org/2000/svg%22 width=%22160%22 height=%22160%22><filter id=%22n%22><feTurbulence type=%22fractalNoise%22 baseFrequency=%220.9%22 numOctaves=%222%22 stitchTiles=%22stitch%22/></filter><rect width=%22100%25%22 height=%22100%25%22 filter=%22url(%23n)%22 opacity=%220.5%22/></svg>')]"
        />

        <div className="relative flex flex-1 flex-col px-5 pt-28 sm:px-10 sm:pt-36 lg:px-14 lg:pt-[18vh]">
          <h1
            id="hero-title"
            className="hero-display max-w-[15ch] text-[44px] leading-[0.95] text-white min-[400px]:text-[50px] sm:max-w-none sm:text-[64px] lg:text-[clamp(64px,5.6vw,96px)]"
          >
            <span className="block animate-fade-up">Your trading idea,</span>
            <span className="block animate-fade-up [animation-delay:90ms]">built as rules you can test.</span>
            <span className="block animate-fade-up bg-[linear-gradient(90deg,#8f8780_0%,#b3aaa2_60%,#ffb07a_100%)] bg-clip-text text-transparent [animation-delay:180ms]">
              Proven on replay first.
            </span>
          </h1>

          {/* on phones the scene sits in this gap between the headline and the copy */}
          <div id="hero-stage" aria-hidden="true" className="h-[250px] shrink-0 md:hidden" />

          <div className="mt-auto grid gap-5 pb-8 pt-4 md:pt-16 text-[13.5px] leading-[1.6] sm:pb-10 md:grid-cols-12 md:gap-8 animate-fade-up [animation-delay:320ms]">
            <p className="font-medium leading-snug text-accent md:col-span-3">
              Every trade explained,
              <br />
              every rule versioned.
            </p>
            <p className="max-w-[46ch] text-white/70 md:col-span-4 md:col-start-6">
              AI Trading Studio turns a plain-language idea into explicit, editable rules, replays them on a deterministic
              engine and paper-trades them on synthetic data — while an independent risk engine keeps veto power over
              every order.
            </p>
            <p className="text-white/70 md:col-span-3 md:col-start-10">
              And when real money is involved?
              <br />
              <span className="text-white">
                Real trading is off by default. No API key, wallet or deposit required.
              </span>
            </p>
          </div>
        </div>

        <nav aria-label="Get started" className="relative grid grid-cols-1 border-t border-white/[0.09] sm:grid-cols-3">
          <CtaCell href={appHref("/studio")} tone="ember">
            Build a strategy
          </CtaCell>
          <CtaCell href="#how" tone="light">
            See how it works
          </CtaCell>
          <CtaCell href="#demo" tone="dark">
            Watch a demo replay
          </CtaCell>
        </nav>
      </div>
    </section>
  );
}
