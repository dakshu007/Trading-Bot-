# Data contract

## Provenance
The only data source in this build is a **deterministic synthetic fixture** (`fixture-solana-synthetic`, generator `synthetic-cp-v1`, PRNG `xoshiro256ss-v1`, seed 20260101). 18 invented tokens on three *fixture* venues modelled loosely on Pump.fun / PumpSwap / Meteora pool mechanics (`supported: false` — no genuine venue support is claimed). 3 hours, 67,220 events, manifest hash `sha256:6be6a46c…4154d`. `pnpm seed` writes `fixtures/market/manifest.json` and the first 500 events.

Every API payload that carries market data includes `synthetic: true` / `dataLabel: "Synthetic demo data"`; exports are labelled `SYNTHETIC DEMO DATA`. Paper sessions are labelled **Demo replay**, never "Live paper".

## MarketEvent (schema v1)
`seq`, `sourceId`, `venue` (u16 index), `inst` (u32 index), `sourceTimeMs` (nullable), `receiptTimeMs`, `slot`, `signature`, `ixIndex`, `commitment`, `ordering` (quality flag), `payload` ∈ `InstrumentDiscovered | Swap{side, trader, baseAmount, quoteAmount, baseReserveAfter, quoteReserveAfter} | LiquidityChange | FeedHealth`. Quantities are integer atomic units (`u128`, strings in JSON). Receipt delay 40–250 ms is simulated, monotonic per instrument.

## Integrity
- Deterministic ordering by `(receiptTimeMs, seq)`; IDs distinguish multiple events per transaction.
- One injected outage (fixture-pumpswap, 25 s, `missingIntervals` in the manifest): events dropped and not backfilled; features for that venue become **Unknown** and entries are blocked (`FeedGap`).
- Unknown ≠ zero: missing or warming-up features evaluate to Unknown; entries require True.
- Candle indicators update only on candle close — no same-candle lookahead.
- Delisted/abandoned behaviour: some fixture tokens decay to inactivity; nothing is removed (no survivorship filter).

## Not implemented
Real providers, corrections/forks, late-event watermarks beyond the fixture, Parquet storage, licensing metadata for real data.
