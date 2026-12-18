/** Pure helpers for editing a StrategyDoc in the visual rule editor. All money is exact (string decimal ↔ atomic). */
import type { ExprDoc, LiteralType, OperandDoc, StrategyDoc } from "@/lib/types-studio";

export const clone = <T,>(v: T): T => JSON.parse(JSON.stringify(v)) as T;

/** "1.5" → "1500000000"; returns null when not a valid non-negative decimal with ≤ 9 decimals. */
export function solToAtomic(input: string): string | null {
  const s = input.trim();
  if (!/^\d+(\.\d{0,9})?$/.test(s) && !/^\.\d{1,9}$/.test(s)) return null;
  const [i = "0", f = ""] = s.split(".");
  const atomic = BigInt(i || "0") * 1_000_000_000n + BigInt((f + "000000000").slice(0, 9) || "0");
  return atomic.toString();
}

/** "1500000000" → "1.5" (exact, trimmed). */
export function atomicToSol(atomic: string | number | undefined | null): string {
  if (atomic === undefined || atomic === null || atomic === "") return "";
  const v = BigInt(atomic);
  const i = v / 1_000_000_000n;
  const f = (v % 1_000_000_000n).toString().padStart(9, "0").replace(/0+$/, "");
  return f ? `${i}.${f}` : i.toString();
}

export const FEATURE_LABELS: Record<string, string> = {
  price: "Price",
  liquidity_quote: "Pool liquidity",
  market_age: "Market age",
  data_age: "Data age",
  swap_count: "Swap count",
  volume_quote: "Volume",
  buy_count: "Buy count",
  sell_count: "Sell count",
  buy_volume_quote: "Buy volume",
  sell_volume_quote: "Sell volume",
  unique_traders: "Unique traders",
  return: "Price change",
  sma: "SMA",
  ema: "EMA",
  rsi: "RSI",
  atr: "ATR",
  macd: "MACD line",
  macd_signal: "MACD signal",
  bollinger_upper: "Bollinger upper",
  bollinger_lower: "Bollinger lower",
};

export const WINDOWED = new Set(["swap_count", "volume_quote", "buy_count", "sell_count", "buy_volume_quote", "sell_volume_quote", "unique_traders", "return"]);
export const WINDOW_OPTIONS = [
  { ms: 15_000, label: "15 s" },
  { ms: 60_000, label: "1 min" },
  { ms: 300_000, label: "5 min" },
  { ms: 900_000, label: "15 min" },
  { ms: 1_800_000, label: "30 min" },
  { ms: 3_600_000, label: "1 h" },
];
export const INTERVAL_OPTIONS = [
  { ms: 15_000, label: "15 s candles" },
  { ms: 60_000, label: "1 min candles" },
  { ms: 300_000, label: "5 min candles" },
];

export const CMP_OPS: { op: string; label: string }[] = [
  { op: "gte", label: "≥" },
  { op: "gt", label: ">" },
  { op: "lte", label: "≤" },
  { op: "lt", label: "<" },
];

export function isGroup(e: ExprDoc) {
  return e.op === "all" || e.op === "any";
}
export function isComparison(e: ExprDoc) {
  return !!e.left && !!e.right;
}
export function isLiteral(o?: OperandDoc) {
  return !!o && o.type !== undefined && o.feature === undefined;
}

/** Returns the editable list of top-level entry conditions plus the group operator. */
export function entryList(doc: StrategyDoc): { op: "all" | "any"; children: ExprDoc[]; wrapped: boolean } {
  const e = doc.entry;
  if (isGroup(e)) return { op: e.op as "all" | "any", children: e.children ?? [], wrapped: false };
  return { op: "all", children: [e], wrapped: true };
}

export function setEntryList(doc: StrategyDoc, op: "all" | "any", children: ExprDoc[]): StrategyDoc {
  const d = clone(doc);
  d.entry = children.length === 1 && op === "all" ? clone(children[0]!) : { op, children: clone(children) };
  return d;
}

/** Rule ids emitted by the compiler for top-level entry conditions. */
export function entryRuleId(index: number, wrapped: boolean) {
  return wrapped ? "entry" : `entry.${index}`;
}

/** Literal display value in user units: SOL for quote_atomic, % for bps, minutes for durations. */
export function literalToInput(o: OperandDoc): string {
  const v = o.value;
  switch (o.type) {
    case "quote_atomic":
      return atomicToSol(String(v ?? "0"));
    case "bps":
      return String(Number(v ?? 0) / 100);
    case "duration_ms":
      return String(Number(v ?? 0) / 60_000);
    default:
      return String(v ?? "");
  }
}

export function literalUnit(t?: LiteralType): string {
  switch (t) {
    case "quote_atomic":
      return "SOL";
    case "bps":
      return "%";
    case "duration_ms":
      return "min";
    case "count":
      return "count";
    case "index":
      return "index (0–100)";
    case "price":
      return "SOL / token";
    default:
      return "";
  }
}

/** Parse a user-unit input back into a literal value. Returns null if invalid. */
export function inputToLiteral(t: LiteralType | undefined, input: string): number | string | null {
  const s = input.trim();
  if (s === "") return null;
  switch (t) {
    case "quote_atomic":
      return solToAtomic(s);
    case "bps": {
      const n = Number(s);
      return Number.isFinite(n) ? Math.round(n * 100) : null;
    }
    case "duration_ms": {
      const n = Number(s);
      return Number.isFinite(n) && n >= 0 ? Math.round(n * 60_000) : null;
    }
    case "count": {
      const n = Number(s);
      return Number.isInteger(n) && n >= 0 ? n : null;
    }
    default: {
      const n = Number(s);
      return Number.isFinite(n) ? n : null;
    }
  }
}

export interface ConditionPreset {
  id: string;
  label: string;
  hint: string;
  expr: ExprDoc;
}

export const CONDITION_PRESETS: ConditionPreset[] = [
  { id: "activity", label: "Unusual activity", hint: "Swaps in last 1 min ≥ 15", expr: { op: "gte", left: { feature: "swap_count", windowMs: 60_000 }, right: { type: "count", value: 15 } } },
  { id: "liquidity", label: "Minimum liquidity", hint: "Pool liquidity ≥ 80 SOL", expr: { op: "gte", left: { feature: "liquidity_quote" }, right: { type: "quote_atomic", value: "80000000000" } } },
  { id: "momentum", label: "Short-term momentum", hint: "Price change over 5 min ≥ 3%", expr: { op: "gte", left: { feature: "return", windowMs: 300_000 }, right: { type: "bps", value: 300 } } },
  { id: "dip", label: "Price dip", hint: "Price change over 15 min ≤ −10%", expr: { op: "lte", left: { feature: "return", windowMs: 900_000 }, right: { type: "bps", value: -1000 } } },
  { id: "rsi", label: "RSI oversold", hint: "RSI(14) on 1 min candles < 30", expr: { op: "lt", left: { feature: "rsi", intervalMs: 60_000, period: 14 }, right: { type: "index", value: 30 } } },
  { id: "volume", label: "Minimum volume", hint: "Volume over 5 min ≥ 20 SOL", expr: { op: "gte", left: { feature: "volume_quote", windowMs: 300_000 }, right: { type: "quote_atomic", value: "20000000000" } } },
  { id: "traders", label: "Unique traders", hint: "Unique traders over 5 min ≥ 20", expr: { op: "gte", left: { feature: "unique_traders", windowMs: 300_000 }, right: { type: "count", value: 20 } } },
  { id: "pressure", label: "Buy pressure", hint: "Buys in last 1 min > sells", expr: { op: "gt", left: { feature: "buy_count", windowMs: 60_000 }, right: { feature: "sell_count", windowMs: 60_000 } } },
  { id: "ema-cross", label: "EMA crossover", hint: "EMA(9) crosses above EMA(21), 1 min", expr: { op: "crosses_above", left: { feature: "ema", intervalMs: 60_000, period: 9 }, right: { feature: "ema", intervalMs: 60_000, period: 21 } } },
  { id: "age", label: "Market age", hint: "Market age ≥ 10 min", expr: { op: "gte", left: { feature: "market_age" }, right: { type: "duration_ms", value: 600_000 } } },
];

export function blankDoc(): StrategyDoc {
  return {
    schemaVersion: 1,
    name: "Untitled strategy",
    universe: { venues: ["fixture-meteora", "fixture-pumpfun", "fixture-pumpswap"], quoteAssets: ["SOL"], minInstrumentAgeMs: 300_000 },
    trigger: { kind: "market_event", eventKinds: ["swap"] },
    entry: clone(CONDITION_PRESETS[0]!.expr),
    sizing: { kind: "fixed_quote", amountAtomic: "1000000000" },
    exits: { stopLossBps: 800, takeProfitBps: 1500, maxHoldMs: 1_800_000 },
    limits: { maxOpenPositions: 2, maxOrderQuoteAtomic: "1000000000", maxSlippageBps: 300, maxDataAgeMs: 15_000, cooldownMs: 600_000 },
    costProfileId: "fixture-cost-v1",
  };
}

export function featureParamsLabel(o: OperandDoc): string {
  if (!o.feature) return "";
  const parts: string[] = [];
  if (o.windowMs) parts.push(WINDOW_OPTIONS.find((w) => w.ms === o.windowMs)?.label ?? `${o.windowMs / 1000}s`);
  if (o.intervalMs) parts.push(`${o.intervalMs / 1000 >= 60 ? `${o.intervalMs / 60_000}m` : `${o.intervalMs / 1000}s`} candles`);
  if (o.period) parts.push(`period ${o.period}`);
  if (o.fast && o.slow) parts.push(`${o.fast}/${o.slow}${o.signal ? `/${o.signal}` : ""}`);
  if (o.stdDevX100) parts.push(`k=${o.stdDevX100 / 100}`);
  return parts.join(" · ");
}
