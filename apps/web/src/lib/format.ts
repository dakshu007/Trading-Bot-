/** Formatting helpers. Quote amounts are integer lamport-style atomic strings (9 decimals, SOL). */
export const QUOTE = "SOL";
const DEC = 9n;
const ONE = 10n ** DEC;

export function toBig(a: string | number | bigint | null | undefined): bigint {
  if (a === null || a === undefined || a === "") return 0n;
  if (typeof a === "bigint") return a;
  if (typeof a === "number") return BigInt(Math.trunc(a));
  return BigInt(a);
}

/** Atomic (9-decimal) string → human SOL string with `dp` decimals, exact (no float). */
export function sol(a: string | number | bigint | null | undefined, dp = 3, opts?: { sign?: boolean; unit?: boolean }): string {
  if (a === null || a === undefined) return "—";
  const v = toBig(a);
  const neg = v < 0n;
  const abs = neg ? -v : v;
  const scale = 10n ** BigInt(dp);
  const rounded = (abs * scale + ONE / 2n) / ONE;
  const int = rounded / scale;
  const frac = rounded % scale;
  const intStr = int.toString().replace(/\B(?=(\d{3})+(?!\d))/g, ",");
  const s = dp > 0 ? `${intStr}.${frac.toString().padStart(dp, "0")}` : intStr;
  const sign = neg && rounded !== 0n ? "−" : opts?.sign && rounded !== 0n ? "+" : "";
  return `${sign}${s}${opts?.unit === false ? "" : " " + QUOTE}`;
}

export function solNum(a: string | number | bigint | null | undefined): number {
  return Number(toBig(a)) / 1e9;
}

export function bps(v: number | null | undefined, opts?: { sign?: boolean; dp?: number }): string {
  if (v === null || v === undefined || !Number.isFinite(v)) return "—";
  const pct = v / 100;
  const dp = opts?.dp ?? (Math.abs(pct) >= 100 ? 0 : 2);
  const s = Math.abs(pct).toLocaleString("en-US", { minimumFractionDigits: dp, maximumFractionDigits: dp });
  const sign = pct < 0 ? "−" : opts?.sign && pct > 0 ? "+" : "";
  return `${sign}${s}%`;
}

export function pct(v: number | null | undefined, dp = 1): string {
  if (v === null || v === undefined || !Number.isFinite(v)) return "—";
  return `${(v * 100).toFixed(dp)}%`;
}

export function num(v: number | null | undefined, dp = 2): string {
  if (v === null || v === undefined || !Number.isFinite(v)) return "—";
  return v.toLocaleString("en-US", { minimumFractionDigits: dp, maximumFractionDigits: dp });
}

export function int(v: number | null | undefined): string {
  if (v === null || v === undefined || !Number.isFinite(v)) return "—";
  return Math.round(v).toLocaleString("en-US");
}

export function price(v: number | null | undefined): string {
  if (v === null || v === undefined || !Number.isFinite(v)) return "—";
  if (v === 0) return "0";
  if (Math.abs(v) >= 1) return v.toFixed(4);
  const digits = Math.max(2, -Math.floor(Math.log10(Math.abs(v))) + 3);
  return v.toFixed(Math.min(digits, 12));
}

export function duration(ms: number | null | undefined): string {
  if (ms === null || ms === undefined) return "—";
  if (ms < 1000) return `${Math.round(ms)} ms`;
  const s = ms / 1000;
  if (s < 60) return `${s.toFixed(s < 10 ? 1 : 0)} s`;
  const m = s / 60;
  if (m < 60) return `${m.toFixed(m < 10 ? 1 : 0)} min`;
  const h = m / 60;
  if (h < 48) return `${h.toFixed(1)} h`;
  return `${(h / 24).toFixed(1)} d`;
}

export function ns(v: number | null | undefined): string {
  if (v === null || v === undefined || !Number.isFinite(v)) return "—";
  if (v < 1000) return `${Math.round(v)} ns`;
  if (v < 1_000_000) return `${(v / 1000).toFixed(v < 10_000 ? 2 : 1)} µs`;
  return `${(v / 1_000_000).toFixed(2)} ms`;
}

/** UTC timestamp: "2026-01-01 00:12:03 UTC". */
export function utc(ms: number | null | undefined, opts?: { seconds?: boolean; date?: boolean }): string {
  if (ms === null || ms === undefined) return "—";
  const d = new Date(ms);
  const iso = d.toISOString();
  const time = iso.slice(11, opts?.seconds === false ? 16 : 19);
  return opts?.date === false ? time : `${iso.slice(0, 10)} ${time}`;
}

export function utcTime(ms: number | null | undefined): string {
  return utc(ms, { date: false });
}

export function ago(ms: number | null | undefined, now = Date.now()): string {
  if (!ms) return "—";
  const d = Math.max(0, now - ms);
  if (d < 5000) return "just now";
  return `${duration(d)} ago`;
}

export function shortHash(h: string | null | undefined, n = 8): string {
  if (!h) return "—";
  const s = h.replace(/^sha256:/, "");
  return `${s.slice(0, n)}…${s.slice(-4)}`;
}

export function shortId(s: string | null | undefined, n = 4): string {
  if (!s) return "—";
  return s.length > n * 2 + 1 ? `${s.slice(0, n)}…${s.slice(-n)}` : s;
}

export function tone(v: number | bigint | null | undefined): "pos" | "neg" | "flat" {
  if (v === null || v === undefined) return "flat";
  const n = typeof v === "bigint" ? Number(v) : v;
  return n > 0 ? "pos" : n < 0 ? "neg" : "flat";
}
