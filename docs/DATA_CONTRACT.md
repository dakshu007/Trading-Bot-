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

## Live source (opt-in, `MARKET_DATA_PROVIDER=geckoterminal`)
- Provider: GeckoTerminal public REST API (free, no key, attribution required and shown). `sourceId` 2, `datasetId` `live-geckoterminal`, `synthetic: false`.
- Only SOL-quoted pools with known decimals, price and liquidity are tradable; others are listed but disabled. Venue ids `live-pumpswap`, `live-pumpfun`, `live-raydium`, `live-meteora`, `live-orca`, `live-other` (`supported: false`: we read trades, we do not execute on any venue).
- Trades are polled (≤ 10 requests/min, 8 s cadence, round-robin over pools). The first poll only seeds the de-duplication set: **history is not backfilled**, so rolling windows warm up from session start (2–60 min, from the strategy's longest window).
- `sourceTimeMs` = block time; `receiptTimeMs` = our poll time. Observed lag is 30–80 s, so live variants raise `maxDataAgeMs` to ≥ 120 s and say so in the version note.
- Ordering: `(block, eventIndex, tx)` within a poll; `ordering = SlotOnly`, `commitment = Unknown` (the source does not state it).
- De-duplication by trade id (bounded 4,000-id set). A full page with no overlap is a **possible gap**: a `FeedHealth::Degraded` event freezes entries on that venue until a clean poll. No poll for 180 s marks the session stale (entries frozen).
- Reserves are **estimated** (`reserve_in_usd / 2`, then held at constant product per trade, re-anchored every ~2 min). Fills are a price-based approximation, not an on-chain execution replay.
- Anomalous trades (zero/negative amounts, wrong mint) are skipped and counted, never guessed.

## Not implemented
Streaming providers, historical backfill of real data, corrections/forks, late-event watermarks beyond the fixture, Parquet storage, licensing metadata for real data.
