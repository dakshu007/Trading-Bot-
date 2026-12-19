# AI Trading Studio

Describe a trading idea in plain words → get explicit, editable rules → replay them on a deterministic engine → paper-trade them on a virtual account — while an independent risk engine keeps veto power over every order.

> **Demo build.** Solana-spot *model*, mock AI, simulated execution. Synthetic data by default; real market data only when you opt in with `pnpm dev:live`. **Real-money trading is disabled** and refused at the API and the signer. Simulated results are not predictions of live performance.

![Landing page](docs/screenshots/landing.png)

| Strategy Studio | Backtest results |
|---|---|
| ![Studio](docs/screenshots/studio.png) | ![Backtest](docs/screenshots/backtest.png) |

## Quick start (no API keys, no wallet)

Prerequisites: Rust ≥ 1.85 (tested 1.97), Node ≥ 20 (tested 22), pnpm 10.

```bash
pnpm install
```

```bash
pnpm dev
```

Open http://localhost:3000 — the landing page; **Open the studio** goes to `/studio`. `pnpm dev` builds and starts the Rust API on `127.0.0.1:8787` (release build) and the Next.js app on `:3000`. Configuration: copy `.env.example` to `.env` if you need to change ports or the data directory (all defaults are safe).

## Live data mode (free, opt-in)

Either open **Settings → Integrations**, switch on what you want and press **Save & test**
(no restart; saved for next time), or start with everything on:

```bash
pnpm dev:live
```

Three free integrations, no keys or sign-up needed:

| Integration | What is real | What is not |
|---|---|---|
| **Live market data** (GeckoTerminal public API) | Real Solana pools and trades on `/markets/live`; **Live paper** sessions run the same engine and risk checks on them | Fills are simulated against estimated reserves; virtual funds; data arrives 30–80 s late; free API is rate-limited |
| **Solana RPC** (public mainnet endpoint, read-only) | Network status; watch any public address (SOL + token balances) in **Portfolio → Wallet**; Phantom connect reads your address only | Never signs or sends anything on mainnet |
| **Devnet sandbox signer** | A real sign → send → confirm on Solana **devnet** (test network, worthless SOL) from **Deployments**, after a rehearsal | Memo-only transactions; refuses mainnet by genesis hash. Fund the address shown with free devnet SOL at https://faucet.solana.com |

| Live markets | Live paper session |
|---|---|
| ![Live markets](docs/screenshots/live-markets.png) | ![Live paper](docs/screenshots/live-paper.png) |

Optional keys, entered in **Settings → Integrations**:
- **CoinGecko API key** (free Demo or paid). It raises the market-data request budget, so there are fewer rate-limit pauses. It doesn't remove the provider's 30–80 s indexing delay. The CoinGecko endpoints aren't verified from the build machine; *Save & test* makes one real request and applies the key only if that request succeeds.
- **Solana RPC URL** from any provider (it often contains a key). Read-only use only.

Keys are checked before use and stored only on your computer in `.data/integrations.json` (owner-only, git-ignored). They are never sent back to the browser, logged, or given to an AI model. **Reset to startup flags** deletes them.

Real-money trading stays disabled in every mode. Never paste a seed phrase or private key anywhere in this app.

## Landing page on GitHub Pages

`scripts/build-pages.sh` exports the landing page alone as static files (`apps/web/out`), and
`.github/workflows/pages.yml` publishes it. The studio itself needs the Rust API, so on Pages its
buttons lead to a "Run it locally" section. One-time setup: repository **Settings → Pages → Source: GitHub Actions**.

## Commands
| Command | What it does |
|---|---|
| `pnpm dev` | API + web app for local use (offline, synthetic data) |
| `pnpm dev:live` | Same, with free live market data, read-only Solana RPC and the devnet sandbox signer |
| `pnpm test` | All Rust tests (unit + API integration) + web typecheck |
| `pnpm lint` | `cargo clippy -D warnings` + TypeScript strict check |
| `pnpm e2e` | Production web build + in-memory API + Playwright browser journeys |
| `pnpm seed` | Regenerate the synthetic fixture manifest (`fixtures/market/`) |
| `pnpm bench` | Release-build engine benchmarks → `docs/bench/latest.json` ([results](docs/BENCHMARKS.md)) |
| `pnpm evals` | Run the 60-case model-eval corpus against the **mock** provider → `docs/evals/mock-report.json` |

## What works
- **Strategy Studio** — chat with a deterministic mock assistant (streamed, cancellable) that proposes rules; every proposal shows assumptions, a semantic diff and validation before you accept it. Edit rule cards, validate live, save immutable versions (content-hashed), compare versions.
- **Backtesting Lab** — replay any version over the fixture with selectable cost profile, capital, seed, delay and failure overrides; equity, drawdown, distribution, in-/out-of-sample split, trades, orders, decision traces with rule-by-rule evidence, export.
- **Demo paper trading** — virtual account replaying the recorded fixture at 10–600× through the same engine; pause entries, resume, stop, request closure; live decision timeline. Labelled *Demo replay*.
- **Optimization Lab** — bounded parameter grids, train/validation selection, one-shot held-out evaluation, save a candidate as a new draft version (never auto-deployed).
- **Live paper (opt-in)** — pick up to 3 real Solana pools; one click creates a live-data version of a strategy (new immutable version); feed lag, poll health, gaps and warm-up shown live.
- **Deployment Center** — rehearsal review of an exact revision, budget and limits; devnet signing rehearsal (opt-in); live activation always refused.
- **Markets, Portfolio, Trades, Operations, Model Lab, Settings**, and a persistent workspace **Emergency stop** in the header (durable across restarts).

## Architecture
```
apps/web            Next.js 16 · React 19 · Tailwind 4 (landing + product UI)
crates/domain       events, atomic amounts, canonical JSON/hashes, seeded PRNG
crates/strategy     schema, compiler, three-valued evaluator, diffs, templates
crates/indicators   incremental rolling windows + candle indicators (no lookahead)
crates/market-data  venue registry, synthetic fixture generator, snapshots
crates/risk         policy, reservations, typed denials, stop state
crates/simulator    cost profiles, delayed constant-product fills, failures
crates/ledger       double-entry, hash-chained virtual ledger
crates/engine       event loop shared by replay/paper, metrics, optimizer
crates/ai           model interface, routing, mock provider, prompts, eval harness
crates/adapters     GeckoTerminal client, read-only Solana RPC, devnet sandbox signer
crates/api          Axum control API, JSONL journal, jobs, demo sessions
crates/bench        seed / bench / evals CLI
```
Decisions and deviations from the spec: [`docs/decisions/`](docs/decisions). Status and acceptance matrix: [`docs/STATUS.md`](docs/STATUS.md).

## Docs
[Implementation plan](docs/IMPLEMENTATION_PLAN.md) · [Status](docs/STATUS.md) · [Integration checklist](docs/INTEGRATION_CHECKLIST.md) · [Security](docs/SECURITY.md) · [Risk policy](docs/RISK_POLICY.md) · [Data contract](docs/DATA_CONTRACT.md) · [Benchmarks](docs/BENCHMARKS.md) · [Runbooks](docs/runbooks)

## Not financial advice
This software is a research and education tool. It does not guarantee profits, it does not provide investment advice, and nothing in it has been reviewed for regulatory compliance.
