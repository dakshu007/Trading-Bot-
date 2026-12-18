import { Badge } from "@/components/ui";
import { duration } from "@/lib/format";
import type { MarketRow } from "@/lib/types-ops";

export function FreshnessChip({ row, compact }: { row: Pick<MarketRow, "freshness" | "dataAgeMs">; compact?: boolean }) {
  const f = row.freshness;
  const variant = f === "fresh" ? "positive" : f === "gap" ? "negative" : "warning";
  const age = row.dataAgeMs !== null ? duration(row.dataAgeMs) : null;
  return (
    <Badge variant={variant} title={age ? `${f}: last event ${age} before the snapshot` : "No events"}>
      {compact ? <span className="sr-only">{f}</span> : f} {age && <span className="tabular opacity-80">{age}</span>}
    </Badge>
  );
}

export function VenueLabel({ venue }: { venue: string }) {
  const name = venue.replace(/^fixture-/, "");
  return (
    <span className="inline-flex items-center gap-1.5 text-[12.5px] text-fg-muted">
      {name}
      {venue.startsWith("fixture-") && (
        <span className="rounded border border-warning/30 px-1 font-mono text-[9.5px] uppercase tracking-wider text-warning/90" title="Synthetic fixture venue model, not a supported real venue">
          fixture
        </span>
      )}
    </span>
  );
}

