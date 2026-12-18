import { bps, duration, int, num, price, sol } from "@/lib/format";
import type { TraceValue } from "@/lib/types-studio";

/** Format a decision-trace value using the rule/feature description as a unit hint. Unknown stays "unknown". */
export function fmtTraceValue(v: TraceValue | undefined, hint: string): string {
  if (v === null || v === undefined) return "unknown";
  if (typeof v === "string") return /^-?\d+$/.test(v) ? sol(v, 3) : v;
  if (/price change|%/i.test(hint) && !/rsi/i.test(hint)) return bps(v, { sign: true });
  if (/rsi/i.test(hint)) return num(v, 1);
  if (/age|hold|duration/i.test(hint)) return duration(v);
  if (/price|ema|sma|bollinger|atr|macd/i.test(hint)) return price(v);
  return Number.isInteger(v) ? int(v) : num(v, 2);
}

export const DECISION_LABEL: Record<string, string> = {
  enter: "Entry",
  exit: "Exit",
  skip_false: "Skip · rule false",
  skip_unknown: "Skip · unknown data",
  blocked: "Blocked by risk",
  info: "Lifecycle",
};

export function decisionVariant(d: string): "positive" | "accent" | "warning" | "negative" | "neutral" {
  if (d === "enter") return "positive";
  if (d === "exit") return "accent";
  if (d === "blocked") return "negative";
  if (d === "skip_unknown") return "warning";
  return "neutral";
}

export const STATE_LABEL: Record<string, string> = {
  intent_created: "Intent created",
  risk_reserved: "Risk reserved",
  quote_ready: "Quote ready",
  authorized: "Authorized (mock signer)",
  submitted: "Submitted (simulated)",
  observed: "Observed (simulated)",
  finalized: "Finalized (simulated)",
  blocked: "Blocked",
  rejected: "Rejected",
  expired: "Expired",
  failed: "Failed",
};
