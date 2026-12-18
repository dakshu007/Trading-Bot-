import { useId } from "react";
import { cn } from "@/lib/cn";

export interface TooltipProps {
  /** Tooltip text (also exposed via aria-describedby). */
  content: string;
  children: React.ReactNode;
  side?: "top" | "bottom";
  className?: string;
}

/**
 * CSS-only tooltip that appears on hover and on keyboard focus within the trigger.
 * The trigger should itself be focusable (button/link); the text is linked via aria-describedby.
 */
export function Tooltip({ content, children, side = "top", className }: TooltipProps) {
  const id = useId();
  return (
    <span className={cn("group/tt relative inline-flex", className)} aria-describedby={id}>
      {children}
      <span
        id={id}
        role="tooltip"
        className={cn(
          "pointer-events-none absolute left-1/2 z-50 w-max max-w-64 -translate-x-1/2 rounded-md bg-surface-3 px-2.5 py-1.5 text-xs leading-snug text-fg opacity-0 shadow-lg ring-1 ring-line-strong transition-opacity duration-150 group-hover/tt:opacity-100 group-focus-within/tt:opacity-100",
          side === "top" ? "bottom-full mb-2" : "top-full mt-2",
        )}
      >
        {content}
      </span>
    </span>
  );
}
