import { cn } from "@/lib/cn";

export type BadgeVariant = "neutral" | "accent" | "positive" | "negative" | "warning" | "demo";

const variants: Record<BadgeVariant, string> = {
  neutral: "bg-white/[0.05] text-fg-muted ring-line-strong",
  accent: "bg-accent-soft text-accent ring-accent/30",
  positive: "bg-positive-soft text-positive ring-positive/30",
  negative: "bg-negative-soft text-negative ring-negative/30",
  warning: "bg-warning-soft text-warning ring-warning/30",
  demo: "bg-warning-soft text-warning ring-warning/35 uppercase tracking-[0.08em] font-semibold",
};

export interface BadgeProps extends React.HTMLAttributes<HTMLSpanElement> {
  variant?: BadgeVariant;
}

export function Badge({ variant = "neutral", className, ...props }: BadgeProps) {
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1.5 rounded-full px-2 py-0.5 text-[11px] leading-5 font-medium ring-1 ring-inset whitespace-nowrap",
        variants[variant],
        className,
      )}
      {...props}
    />
  );
}
