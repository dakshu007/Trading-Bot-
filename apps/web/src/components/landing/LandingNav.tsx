"use client";

import Link from "next/link";
import { useEffect, useState } from "react";
import { ArrowRight, Menu, X } from "lucide-react";
import { Wordmark } from "@/components/shell/Logo";
import { ButtonLink } from "@/components/ui/Button";
import { appHref } from "@/lib/site";
import { cn } from "@/lib/cn";

const LINKS = [
  { href: "#product", label: "Product" },
  { href: "#how", label: "How it works" },
  { href: "#safety", label: "Safety" },
  { href: "#engine", label: "Engine" },
  { href: "#model-lab", label: "Model Lab" },
];

export function LandingNav() {
  const [scrolled, setScrolled] = useState(false);
  const [open, setOpen] = useState(false);

  useEffect(() => {
    const on = () => setScrolled(window.scrollY > 8);
    on();
    window.addEventListener("scroll", on, { passive: true });
    return () => window.removeEventListener("scroll", on);
  }, []);

  return (
    <header
      className={cn(
        "sticky top-0 z-50 transition-[background-color,border-color,backdrop-filter] duration-300",
        scrolled || open
          ? "border-b border-line bg-bg/70 backdrop-blur-xl backdrop-saturate-150"
          : "border-b border-transparent",
      )}
    >
      <nav className="mx-auto flex h-16 max-w-[1200px] items-center gap-6 px-5 sm:px-8" aria-label="Site">
        <Link href="/" className="rounded-md" aria-label="Home">
          <Wordmark />
        </Link>
        <ul className="hidden items-center gap-1 md:flex">
          {LINKS.map((l) => (
            <li key={l.href}>
              <a href={l.href} className="rounded-md px-3 py-2 text-[13.5px] text-fg-muted transition-colors hover:text-fg">
                {l.label}
              </a>
            </li>
          ))}
        </ul>
        <div className="ml-auto hidden items-center gap-2 md:flex">
          <ButtonLink href="#how" variant="ghost" size="sm">
            See how it works
          </ButtonLink>
          <ButtonLink href={appHref("/studio")} size="sm">
            Open the studio <ArrowRight className="h-3.5 w-3.5" aria-hidden="true" />
          </ButtonLink>
        </div>
        <button
          type="button"
          className="ml-auto rounded-md p-2 text-fg-muted hover:bg-white/[0.05] hover:text-fg md:hidden"
          aria-label={open ? "Close menu" : "Open menu"}
          aria-expanded={open}
          aria-controls="mobile-menu"
          onClick={() => setOpen((o) => !o)}
        >
          {open ? <X className="h-5 w-5" /> : <Menu className="h-5 w-5" />}
        </button>
      </nav>
      {open && (
        <div id="mobile-menu" className="border-t border-line px-5 pb-5 pt-2 md:hidden">
          <ul className="flex flex-col">
            {LINKS.map((l) => (
              <li key={l.href}>
                <a
                  href={l.href}
                  onClick={() => setOpen(false)}
                  className="block rounded-md px-2 py-3 text-[15px] text-fg-muted hover:text-fg"
                >
                  {l.label}
                </a>
              </li>
            ))}
          </ul>
          <ButtonLink href={appHref("/studio")} className="mt-3 w-full" size="lg">
            Open the studio <ArrowRight className="h-4 w-4" aria-hidden="true" />
          </ButtonLink>
        </div>
      )}
    </header>
  );
}
