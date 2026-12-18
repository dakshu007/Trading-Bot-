import Link from "next/link";
import { Wordmark } from "@/components/shell/Logo";
import { brand } from "@/lib/brand";
import { appHref } from "@/lib/site";

const COLS = [
  {
    title: "Product",
    links: [
      { href: "/studio", label: "Strategy Studio" },
      { href: "/markets", label: "Markets" },
      { href: "/backtests", label: "Backtests" },
      { href: "/paper", label: "Paper trading" },
    ],
  },
  {
    title: "Platform",
    links: [
      { href: "#engine", label: "Engine" },
      { href: "#safety", label: "Safety model" },
      { href: "#model-lab", label: "Model Lab" },
      { href: "/operations", label: "Operations" },
    ],
  },
  {
    title: "Workspace",
    links: [
      { href: "/deployments", label: "Deployment rehearsal" },
      { href: "/portfolio", label: "Portfolio" },
      { href: "/settings", label: "Settings" },
    ],
  },
];

export function Footer() {
  return (
    <footer className="border-t border-line bg-bg-elevated/60">
      <div className="mx-auto max-w-[1200px] px-5 py-14 sm:px-8">
        <div className="grid grid-cols-2 gap-10 sm:grid-cols-3 md:grid-cols-[1.4fr_1fr_1fr_1fr]">
          <div className="col-span-2 sm:col-span-3 md:col-span-1">
            <Wordmark />
            <p className="mt-4 max-w-xs text-[13px] leading-relaxed text-fg-muted">{brand.tagline}</p>
          </div>
          {COLS.map((c) => (
            <nav key={c.title} aria-label={c.title}>
              <h2 className="text-[12px] font-semibold uppercase tracking-[0.12em] text-fg-subtle">{c.title}</h2>
              <ul className="mt-4 space-y-2.5">
                {c.links.map((l) => (
                  <li key={l.href}>
                    {l.href.startsWith("#") || appHref(l.href) !== l.href ? (
                      <a href={appHref(l.href)} className="text-[13.5px] text-fg-muted transition-colors hover:text-fg">
                        {l.label}
                      </a>
                    ) : (
                      <Link href={l.href} className="text-[13.5px] text-fg-muted transition-colors hover:text-fg">
                        {l.label}
                      </Link>
                    )}
                  </li>
                ))}
              </ul>
            </nav>
          ))}
        </div>
        <div className="mt-12 flex flex-col gap-3 border-t border-line pt-6 text-[12px] leading-relaxed text-fg-subtle md:flex-row md:items-start md:justify-between">
          <p className="max-w-2xl">
            Not financial advice. Simulated and paper results do not guarantee live performance. Real-money trading is
            disabled in this build. All market data shown is synthetic demo data.
          </p>
          <p className="shrink-0 font-mono">
            {brand.name} · demo build
          </p>
        </div>
      </div>
    </footer>
  );
}
