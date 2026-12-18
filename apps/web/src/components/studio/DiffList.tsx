import { Minus, Plus, RefreshCw } from "lucide-react";
import type { DiffItem } from "@/lib/types-studio";
import { cn } from "@/lib/cn";

/** Semantic diff rendered as rule/policy changes rather than raw JSON. */
export function DiffList({ items, empty = "No semantic change — the executable rules are identical.", className }: { items: DiffItem[] | null | undefined; empty?: string; className?: string }) {
  if (!items || items.length === 0) return <p className={cn("text-[12.5px] text-fg-subtle", className)}>{empty}</p>;
  return (
    <ul className={cn("space-y-1.5", className)} aria-label="Semantic diff">
      {items.map((d, i) => {
        const Icon = d.change === "added" ? Plus : d.change === "removed" ? Minus : RefreshCw;
        return (
          <li
            key={i}
            className={cn(
              "flex items-start gap-2 rounded-md border px-2.5 py-1.5 text-[12.5px] leading-snug",
              d.change === "added" && "border-positive/25 bg-positive-soft/60",
              d.change === "removed" && "border-negative/25 bg-negative-soft/60",
              d.change !== "added" && d.change !== "removed" && "border-accent/25 bg-accent-soft/60",
            )}
          >
            <Icon className={cn("mt-0.5 size-3.5 shrink-0", d.change === "added" ? "text-positive" : d.change === "removed" ? "text-negative" : "text-accent")} aria-hidden />
            <span className="min-w-0">
              <span className="mr-1.5 font-mono text-[10.5px] uppercase tracking-wide text-fg-subtle">
                {d.change} · {d.area}
              </span>
              {d.change === "changed" ? (
                <span className="text-fg">
                  <span className="text-fg-muted line-through decoration-negative/60">{d.before}</span> → {d.after}
                </span>
              ) : (
                <span className={cn(d.change === "removed" ? "text-fg-muted line-through decoration-negative/50" : "text-fg")}>{d.after ?? d.before}</span>
              )}
            </span>
          </li>
        );
      })}
    </ul>
  );
}
