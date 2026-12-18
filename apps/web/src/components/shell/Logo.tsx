import { brand } from "@/lib/brand";
import { cn } from "@/lib/cn";

/**
 * Original geometric mark: two offset chevrons forming a rising path inside a rounded frame,
 * with a single node marking the decision point.
 */
export function LogoMark({ className, size = 28 }: { className?: string; size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 32 32"
      fill="none"
      aria-hidden="true"
      className={cn("shrink-0", className)}
    >
      <defs>
        <linearGradient id="lm-frame" x1="0" y1="0" x2="32" y2="32" gradientUnits="userSpaceOnUse">
          <stop stopColor="#2a3038" />
          <stop offset="1" stopColor="#14171c" />
        </linearGradient>
        <linearGradient id="lm-stroke" x1="6" y1="24" x2="26" y2="8" gradientUnits="userSpaceOnUse">
          <stop style={{ stopColor: "var(--logo-1, #3fc1f2)" }} />
          <stop offset="1" style={{ stopColor: "var(--logo-2, #e6f8ff)" }} />
        </linearGradient>
      </defs>
      <rect x="0.5" y="0.5" width="31" height="31" rx="8.5" fill="url(#lm-frame)" stroke="rgb(255 255 255 / 0.12)" />
      <path d="M7 22.5 13 16.5l4 4 8-9" stroke="url(#lm-stroke)" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round" />
      <path d="M7 15.5 11 11.5" stroke="rgb(255 255 255 / 0.28)" strokeWidth="2" strokeLinecap="round" />
      <circle cx="25" cy="11.5" r="2.6" style={{ fill: "var(--logo-dot, #7cdcff)" }} />
      <circle cx="25" cy="11.5" r="4.6" style={{ stroke: "var(--logo-ring, rgb(124 220 255 / 0.35))" }} />
    </svg>
  );
}

export function Wordmark({ className, compact = false }: { className?: string; compact?: boolean }) {
  return (
    <span className={cn("inline-flex items-center gap-2.5", className)}>
      <LogoMark />
      <span className="text-[15px] font-semibold tracking-tight text-fg">
        {compact ? brand.short : brand.name}
      </span>
    </span>
  );
}
