"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useState } from "react";
import {
  Activity,
  BarChart3,
  Bot,
  BriefcaseBusiness,
  ChevronsLeft,
  ChevronsRight,
  FlaskConical,
  History,
  LineChart,
  Menu,
  MessagesSquare,
  Rocket,
  Settings,
  SlidersHorizontal,
  Store,
  X,
  type LucideIcon,
} from "lucide-react";
import { Wordmark, LogoMark } from "./Logo";
import { Badge } from "@/components/ui/Badge";
import { cn } from "@/lib/cn";
import { useProviders } from "@/components/live/LiveBits";

export interface NavItem {
  href: string;
  label: string;
  icon: LucideIcon;
}

export const NAV_ITEMS: NavItem[] = [
  { href: "/studio", label: "Strategy Studio", icon: MessagesSquare },
  { href: "/markets", label: "Markets", icon: Store },
  { href: "/backtests", label: "Backtests", icon: History },
  { href: "/paper", label: "Paper Trading", icon: LineChart },
  { href: "/optimize", label: "Optimization", icon: SlidersHorizontal },
  { href: "/deployments", label: "Deployments", icon: Rocket },
  { href: "/portfolio", label: "Portfolio", icon: BriefcaseBusiness },
  { href: "/trades", label: "Trades", icon: BarChart3 },
  { href: "/operations", label: "Operations", icon: Activity },
  { href: "/model-lab", label: "Model Lab", icon: FlaskConical },
  { href: "/settings", label: "Settings", icon: Settings },
];

export interface AppShellProps {
  children: React.ReactNode;
  /** Right side of the header — e.g. the persistent Emergency stop button. */
  headerActions?: React.ReactNode;
  /** Health indicator slot shown in the header (e.g. <StatusDot status="ok" label="Engine healthy" />). */
  health?: React.ReactNode;
  /** Workspace label in the header. */
  workspaceName?: string;
  /** Mode chip text. */
  modeLabel?: string;
}

function isActive(pathname: string, href: string) {
  return pathname === href || pathname.startsWith(href + "/");
}

function NavList({ collapsed, onNavigate }: { collapsed: boolean; onNavigate?: () => void }) {
  const pathname = usePathname() ?? "";
  return (
    <ul className="flex flex-col gap-0.5">
      {NAV_ITEMS.map(({ href, label, icon: Icon }) => {
        const active = isActive(pathname, href);
        return (
          <li key={href}>
            <Link
              href={href}
              onClick={onNavigate}
              aria-current={active ? "page" : undefined}
              title={collapsed ? label : undefined}
              className={cn(
                "group flex h-9 items-center gap-3 rounded-lg px-2.5 text-[13px] font-medium transition-colors",
                active
                  ? "bg-white/[0.06] text-fg shadow-[inset_0_0_0_1px_var(--color-line)]"
                  : "text-fg-muted hover:bg-white/[0.035] hover:text-fg",
                collapsed && "justify-center px-0",
              )}
            >
              <Icon
                className={cn("h-4 w-4 shrink-0", active ? "text-accent" : "text-fg-subtle group-hover:text-fg-muted")}
                aria-hidden="true"
              />
              <span className={cn(collapsed && "sr-only")}>{label}</span>
            </Link>
          </li>
        );
      })}
    </ul>
  );
}

export function AppShell({
  children,
  headerActions,
  health,
  workspaceName = "Demo workspace",
  modeLabel,
}: AppShellProps) {
  // The badge must tell the truth about data: synthetic by default, real market data when the
  // live provider is configured. Execution is simulated in every mode.
  const providers = useProviders();
  const liveData = !!providers.data?.marketData.configured;
  const label = modeLabel ?? (liveData ? "DEMO · real data · simulated fills" : "DEMO · synthetic data");
  const labelTitle = liveData
    ? "Demo replay uses synthetic data; Live paper uses real Solana trades (GeckoTerminal). All fills are simulated with virtual funds."
    : "All market data in this build is synthetic fixture data";
  const [collapsed, setCollapsed] = useState(false);
  const [mobileOpen, setMobileOpen] = useState(false);
  const pathname = usePathname();

  useEffect(() => {
    const stored = window.localStorage.getItem("studio.nav.collapsed");
    if (stored === "1") setCollapsed(true);
  }, []);

  useEffect(() => {
    setMobileOpen(false);
  }, [pathname]);

  useEffect(() => {
    if (!mobileOpen) return;
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && setMobileOpen(false);
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [mobileOpen]);

  const toggleCollapsed = () => {
    setCollapsed((c) => {
      window.localStorage.setItem("studio.nav.collapsed", c ? "0" : "1");
      return !c;
    });
  };

  return (
    <div className="flex min-h-dvh bg-bg text-fg">
      <a
        href="#main"
        className="sr-only focus:not-sr-only focus:fixed focus:left-3 focus:top-3 focus:z-[100] focus:rounded-md focus:bg-surface-3 focus:px-3 focus:py-2 focus:text-sm"
      >
        Skip to content
      </a>

      {/* Desktop sidebar */}
      <aside
        className={cn(
          "sticky top-0 hidden h-dvh shrink-0 flex-col border-r border-line bg-bg-elevated transition-[width] duration-200 lg:flex",
          collapsed ? "w-[64px]" : "w-[232px]",
        )}
        aria-label="Primary"
      >
        <div className={cn("flex h-14 items-center border-b border-line px-4", collapsed && "justify-center px-0")}>
          <Link href="/" aria-label="Home" className="rounded-md">
            {collapsed ? <LogoMark /> : <Wordmark />}
          </Link>
        </div>
        <nav className="flex-1 overflow-y-auto px-2.5 py-3" aria-label="Main navigation">
          <NavList collapsed={collapsed} />
        </nav>
        <div className="border-t border-line p-2.5">
          <button
            type="button"
            onClick={toggleCollapsed}
            className={cn(
              "flex h-9 w-full items-center gap-3 rounded-lg px-2.5 text-[13px] text-fg-subtle hover:bg-white/[0.035] hover:text-fg",
              collapsed && "justify-center px-0",
            )}
            aria-label={collapsed ? "Expand navigation" : "Collapse navigation"}
            aria-expanded={!collapsed}
          >
            {collapsed ? <ChevronsRight className="h-4 w-4" /> : <ChevronsLeft className="h-4 w-4" />}
            {!collapsed && <span>Collapse</span>}
          </button>
        </div>
      </aside>

      {/* Mobile drawer */}
      {mobileOpen && (
        <div className="fixed inset-0 z-50 lg:hidden" role="dialog" aria-modal="true" aria-label="Navigation">
          <button
            type="button"
            className="absolute inset-0 bg-black/60 backdrop-blur-sm"
            aria-label="Close navigation"
            onClick={() => setMobileOpen(false)}
          />
          <div className="absolute inset-y-0 left-0 flex w-[272px] flex-col border-r border-line bg-bg-elevated shadow-2xl">
            <div className="flex h-14 items-center justify-between border-b border-line px-4">
              <Wordmark />
              <button
                type="button"
                onClick={() => setMobileOpen(false)}
                className="rounded-md p-1.5 text-fg-muted hover:bg-white/[0.05] hover:text-fg"
                aria-label="Close navigation"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <nav className="flex-1 overflow-y-auto px-2.5 py-3" aria-label="Main navigation">
              <NavList collapsed={false} onNavigate={() => setMobileOpen(false)} />
            </nav>
          </div>
        </div>
      )}

      <div className="flex min-w-0 flex-1 flex-col">
        <header className="sticky top-0 z-40 flex h-14 items-center gap-3 border-b border-line bg-bg/80 px-3 backdrop-blur-xl sm:px-5">
          <button
            type="button"
            onClick={() => setMobileOpen(true)}
            className="rounded-md p-2 text-fg-muted hover:bg-white/[0.05] hover:text-fg lg:hidden"
            aria-label="Open navigation"
            aria-expanded={mobileOpen}
          >
            <Menu className="h-5 w-5" />
          </button>
          <div className="flex min-w-0 items-center gap-2.5">
            <span className="hidden h-6 w-6 items-center justify-center rounded-md bg-surface-3 text-fg-muted sm:inline-flex">
              <Bot className="h-3.5 w-3.5" aria-hidden="true" />
            </span>
            <span className="truncate text-[13px] font-medium text-fg">{workspaceName}</span>
            <Badge variant="demo" className="hidden sm:inline-flex" title={labelTitle}>
              {label}
            </Badge>
            <Badge variant="demo" className="sm:hidden">
              DEMO
            </Badge>
          </div>
          <div className="ml-auto flex items-center gap-3">
            {health && <div className="hidden md:block">{health}</div>}
            {headerActions}
          </div>
        </header>
        <main id="main" className="min-w-0 flex-1">
          {children}
        </main>
      </div>
    </div>
  );
}
