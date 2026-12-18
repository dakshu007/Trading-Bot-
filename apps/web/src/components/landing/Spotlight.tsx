"use client";

import { useCallback } from "react";
import { cn } from "@/lib/cn";

/** Card with a cursor-following spotlight fill and border glow. */
export function SpotlightCard({ className, children, ...props }: React.HTMLAttributes<HTMLDivElement>) {
  const onMove = useCallback((e: React.PointerEvent<HTMLDivElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    e.currentTarget.style.setProperty("--mx", `${e.clientX - r.left}px`);
    e.currentTarget.style.setProperty("--my", `${e.clientY - r.top}px`);
  }, []);
  return (
    <div
      onPointerMove={onMove}
      className={cn(
        "spotlight rounded-[18px] bg-gradient-to-b from-surface to-[#0e1014] shadow-[inset_0_0_0_1px_var(--color-line),0_1px_0_0_rgb(255_255_255/0.04)_inset]",
        className,
      )}
      {...props}
    >
      {children}
    </div>
  );
}
