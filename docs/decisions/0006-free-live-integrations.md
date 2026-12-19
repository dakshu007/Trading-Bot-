# 0006 — Free, opt-in live integrations: GeckoTerminal, read-only RPC, devnet sandbox signer

**Status:** accepted 2026-12-19 · owner asked to "build all three and integrate" market data, Solana RPC and a wallet signer, using free options.

## Decision
1. **Market data:** GeckoTerminal public REST API (no key). Polled, not streamed. Feeds a new `Mode::LivePaper` that runs the **same** engine, risk gate, simulator and ledger as replay; only the clock (`Engine::advance_clock` on wall time) and the event source differ. Normalization lives in `studio-market-data::live` (pure, tested against recorded responses in `fixtures/live/`); HTTP lives in `studio-adapters::gecko`.
2. **Solana RPC:** read-only typed client (`studio-adapters::solana`). Public methods cannot broadcast; `sendTransaction` and airdrop are crate-private and reachable only through the sandbox signer.
3. **Signer:** a devnet-only sandbox signer with a throwaway local key. It is a rehearsal of the signing boundary, not a trading signer: the cluster is verified by genesis hash before every signature, and the policy accepts only a single-signer memo transaction.

## Why
- Free and keyless, so the owner can try real data immediately without credentials (spec §0.1 item 7 still holds for paid providers and model keys).
- Keeps one decision engine across modes (spec §0.2) and labels the source everywhere (spec §2.5).
- Exercises the real signing path (blockhash, signature, submission, observation, expiry, reconciliation) with no money at risk.

## Consequences / limits
- 30–80 s data lag and HTTP 429s on the free tier: unsuitable for latency-sensitive strategies. Live variants raise `maxDataAgeMs` to 120 s, disclosed in the version note.
- No backfill, so rolling windows warm up from session start.
- Reserves are estimated, so fills are a price-based approximation.
- Live paper sessions are in memory only.
- Venues remain `supported: false`. No swap transaction building exists; real-money trading remains disabled at config, API and signer.
- Default `pnpm dev` is unchanged: no external calls.

## Addendum 2026-12-19: switching from Settings
At the owner's request, integrations can be turned on and keys entered from **Settings → Integrations**, with no restart.
- Each change is applied all-or-nothing, after one real check per changed integration.
- Settings are saved in `DATA_DIR/integrations.json` and override the startup flags until **Reset**.
- Optional keyed market data: the CoinGecko onchain API (Demo or paid key), which serves the same GeckoTerminal data format under `/onchain` with a higher request budget.
- The CoinGecko base URLs and header names could not be verified from the build environment (host not reachable). The save-time check verifies them on the owner's machine before anything is applied.
- The Claude model key is shown as "not built yet": the real model adapter is a separate milestone.
