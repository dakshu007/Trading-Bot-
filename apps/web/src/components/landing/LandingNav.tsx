"use client";

import Link from "next/link";
import { useEffect, useState } from "react";
import { ArrowUpRight, Menu, X } from "lucide-react";
import { Wordmark } from "@/components/shell/Logo";
import { appHref } from "@/lib/site";
import { cn } from "@/lib/cn";

const LINKS = [
  { href: "#product", label: "Product" },
  { href: "#how", label: "How it works" },
  { href: "#safety", label: "Safety" },
  { href: "#engine", label: "Engine" },
  { href: "#model-lab", label: "Model Lab" },
];

/** Sits inside the hero frame at the top of the page, then floats as a blurred bar on scroll. */
export function LandingNav() {
  const [scrolled, setScrolled] = useState(false);
  const [open, setOpen] = useState(false);

  useEffect(() => {
    const on = () => setScrolled(window.scrollY > 24);
    on();
    window.addEventListener("scroll", on, { passive: true });
    return () => window.removeEventListener("scroll", on);
  }, []);

  const studio = appHref("/studio");
  const StudioLink = ({ className }: { className?: string }) => {
    const cls = cn("group inline-flex items-center gap-2 text-[13.5px] font-medium text-white", className);
    const inner = (
      <>
        Open the studio
        <ArrowUpRight className="h-4 w-4 transition-transform group-hover:-translate-y-0.5 group-hover:translate-x-0.5" aria-hidden="true" />
      </>
    );
    return studio.startsWith("/") ? (
      <Link href={studio} className={cls}>
        {inner}
      </Link>
    ) : (
      <a href={studio} className={cls} onClick={() => setOpen(false)}>
        {inner}
      </a>
    );
  };

  return (
    <header className="fixed inset-x-2 top-2 z-50 sm:inset-x-3 sm:top-3">
      <div
        className={cn(
          "rounded-t-[18px] transition-[background-color,box-shadow,backdrop-filter,border-radius] duration-300 sm:rounded-t-[22px]",
          scrolled || open
            ? "rounded-b-[18px] bg-[#0a0807]/75 shadow-[inset_0_0_0_1px_rgb(255_255_255/0.08)] backdrop-blur-xl backdrop-saturate-150 sm:rounded-b-[22px]"
            : "bg-transparent",
        )}
      >
        <nav className="flex h-16 items-center gap-8 px-5 sm:h-[72px] sm:px-10 lg:px-14" aria-label="Site">
          <Link href="/" className="rounded-md" aria-label="Home">
            <Wordmark />
          </Link>
          <ul className="hidden items-center gap-6 md:flex">
            {LINKS.map((l) => (
              <li key={l.href}>
                <a href={l.href} className="text-[13px] text-white/60 transition-colors hover:text-white">
                  {l.label}
                </a>
              </li>
            ))}
          </ul>
          <div className="ml-auto hidden md:block">
            <StudioLink />
          </div>
          <button
            type="button"
            className="ml-auto rounded-md p-2 text-white/70 hover:bg-white/[0.06] hover:text-white md:hidden"
            aria-label={open ? "Close menu" : "Open menu"}
            aria-expanded={open}
            aria-controls="mobile-menu"
            onClick={() => setOpen((o) => !o)}
          >
            {open ? <X className="h-5 w-5" /> : <Menu className="h-5 w-5" />}
          </button>
        </nav>
        {open && (
          <div id="mobile-menu" className="border-t border-white/[0.08] px-5 pb-5 pt-2 md:hidden">
            <ul className="flex flex-col">
              {LINKS.map((l) => (
                <li key={l.href}>
                  <a
                    href={l.href}
                    onClick={() => setOpen(false)}
                    className="block rounded-md px-2 py-3 text-[15px] text-white/70 hover:text-white"
                  >
                    {l.label}
                  </a>
                </li>
              ))}
            </ul>
            <StudioLink className="mt-2 px-2 py-3 text-[15px]" />
          </div>
        )}
      </div>
    </header>
  );
}
