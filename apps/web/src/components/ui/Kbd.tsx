import { cn } from "@/lib/cn";

export function Kbd({ className, ...props }: React.HTMLAttributes<HTMLElement>) {
  return (
    <kbd
      className={cn(
        "inline-flex h-5 min-w-5 items-center justify-center rounded-[5px] bg-white/[0.06] px-1.5 font-mono text-[11px] text-fg-muted shadow-[inset_0_-1px_0_rgb(255_255_255/0.08),inset_0_0_0_1px_var(--color-line)]",
        className,
      )}
      {...props}
    />
  );
}
