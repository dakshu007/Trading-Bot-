/**
 * Brand configuration. The product name is a working title (see CLAUDE.md §0, §17):
 * change it here and every surface picks it up.
 */
export const brand = {
  name: "AI Trading Studio",
  short: "Studio",
  tagline: "Describe a strategy in plain language. Test it like a quant.",
  description:
    "A strategy studio that turns plain-language trading ideas into explicit, validated rules — then replays, paper-trades and rehearses them on a deterministic engine with an independent risk veto.",
} as const;

export type Brand = typeof brand;
