/**
 * Optimizable parameters derived from a strategy version. Only paths the
 * engine allows (exits, entry literal values, cooldown) are offered, and only
 * when they exist in the base document. Values are edited in display units
 * and converted to the canonical schema units.
 */
import type { StrategyVersion } from "@/lib/types-ops";

export type ParamUnit = "pct" | "min" | "sol" | "count" | "raw";

export interface ParamDef {
  path: string;
  label: string;
  unit: ParamUnit;
  current: string;
  /** Suggested comma-separated values in display units. */
  suggest: string;
}

export const unitLabel: Record<ParamUnit, string> = { pct: "%", min: "min", sol: "SOL", count: "count", raw: "" };

function fromBps(b: number) {
  return +(b / 100).toFixed(4);
}

function solFromAtomic(a: string | number): number {
  return Number(BigInt(String(a))) / 1e9;
}

export function toAtomic(s: string): string | null {
  const t = s.trim();
  if (!/^\d+(\.\d{1,9})?$/.test(t)) return null;
  const [i, f = ""] = t.split(".");
  return (BigInt(i!) * 10n ** 9n + BigInt((f + "000000000").slice(0, 9))).toString();
}

function around(v: number, factors: number[], dp = 2): string {
  const xs = Array.from(new Set(factors.map((f) => +(v * f).toFixed(dp)))).filter((x) => x >= 0);
  return xs.join(", ");
}

export function paramDefs(v: StrategyVersion | null): ParamDef[] {
  if (!v) return [];
  const d = v.doc;
  const out: ParamDef[] = [];
  const ex = d.exits ?? {};
  const exitDefs: [string, string, ParamUnit][] = [
    ["stopLossBps", "Stop loss", "pct"],
    ["takeProfitBps", "Take profit", "pct"],
    ["trailingStopBps", "Trailing stop", "pct"],
    ["maxHoldMs", "Max holding time", "min"],
  ];
  for (const [k, label, unit] of exitDefs) {
    if (ex[k] === undefined || ex[k] === null) continue;
    const cur = unit === "pct" ? fromBps(ex[k]) : +(ex[k] / 60000).toFixed(2);
    out.push({ path: `/exits/${k}`, label, unit, current: String(cur), suggest: around(cur, [0.5, 1, 1.5]) });
  }
  const children: unknown[] = Array.isArray(d.entry?.children) ? d.entry.children : [];
  children.forEach((c, i) => {
    const node = c as { right?: { type?: string; value?: unknown } };
    const r = node.right;
    if (!r || r.type === undefined || r.value === undefined) return;
    const rule = v.rules.find((x) => x.id === `entry.${i}`);
    const label = rule ? `Entry: ${rule.description}` : `Entry rule ${i}`;
    const path = `/entry/children/${i}/right/value`;
    switch (r.type) {
      case "bps": {
        const cur = fromBps(Number(r.value));
        out.push({ path, label, unit: "pct", current: String(cur), suggest: around(cur, [0.5, 1, 2]) });
        break;
      }
      case "quote_atomic": {
        const cur = solFromAtomic(r.value as string);
        out.push({ path, label, unit: "sol", current: String(cur), suggest: around(cur, [0.5, 1, 2], 3) });
        break;
      }
      case "count": {
        const cur = Number(r.value);
        out.push({ path, label, unit: "count", current: String(cur), suggest: around(cur, [0.5, 1, 1.5], 0) });
        break;
      }
      case "duration_ms": {
        const cur = +(Number(r.value) / 60000).toFixed(2);
        out.push({ path, label, unit: "min", current: String(cur), suggest: around(cur, [0.5, 1, 2]) });
        break;
      }
      default: {
        const cur = Number(r.value);
        out.push({ path, label, unit: "raw", current: String(cur), suggest: around(cur, [0.8, 1, 1.2], 4) });
      }
    }
  });
  if (d.limits?.cooldownMs !== undefined) {
    const cur = +(d.limits.cooldownMs / 60000).toFixed(2);
    out.push({ path: "/limits/cooldownMs", label: "Re-entry cooldown", unit: "min", current: String(cur), suggest: around(cur, [0.5, 1, 2]) });
  }
  return out;
}

/** Parse comma-separated display values into canonical API values. Returns an error message on failure. */
export function parseValues(def: ParamDef, text: string): { values: (number | string)[] } | { error: string } {
  const parts = text
    .split(/[,\s]+/)
    .map((x) => x.trim())
    .filter(Boolean);
  if (!parts.length) return { error: `${def.label}: enter at least one value.` };
  if (parts.length > 8) return { error: `${def.label}: at most 8 values.` };
  const values: (number | string)[] = [];
  for (const p of parts) {
    if (def.unit === "sol") {
      const a = toAtomic(p);
      if (a === null) return { error: `${def.label}: “${p}” is not a SOL amount.` };
      values.push(a);
      continue;
    }
    const n = Number(p);
    if (!Number.isFinite(n) || n < 0) return { error: `${def.label}: “${p}” is not a non-negative number.` };
    if (def.unit === "pct") values.push(Math.round(n * 100));
    else if (def.unit === "min") values.push(Math.round(n * 60000));
    else if (def.unit === "count") {
      if (!Number.isInteger(n)) return { error: `${def.label}: counts must be whole numbers.` };
      values.push(n);
    } else values.push(n);
  }
  return { values: Array.from(new Set(values.map(String))).map((x) => (def.unit === "sol" ? x : Number(x))) };
}

/** Render a canonical value in display units for a known path. */
export function displayValue(path: string, value: number | string, base?: StrategyVersion | null): string {
  if (/Bps$/.test(path)) return `${fromBps(Number(value))}%`;
  if (/Ms$/.test(path)) return `${+(Number(value) / 60000).toFixed(2)} min`;
  const m = path.match(/^\/entry\/children\/(\d+)\/right\/value$/);
  if (m && base) {
    const r = base.doc.entry?.children?.[Number(m[1])]?.right;
    if (r?.type === "bps") return `${fromBps(Number(value))}%`;
    if (r?.type === "quote_atomic") return `${solFromAtomic(value)} SOL`;
    if (r?.type === "duration_ms") return `${+(Number(value) / 60000).toFixed(2)} min`;
  }
  if (typeof value === "string" && /^\d{7,}$/.test(value)) return `${solFromAtomic(value)} SOL`;
  return String(value);
}

export function pathLabel(path: string, base?: StrategyVersion | null): string {
  const d = paramDefs(base ?? null).find((x) => x.path === path);
  if (d) return d.label;
  return path;
}
