# AI Trading Studio

Describe a trading idea in plain words → get explicit, editable rules → replay them on a deterministic engine → paper-trade them on a virtual account — while an independent risk engine keeps veto power over every order.

> **Demo build.** Solana-spot *model*, synthetic data only, mock AI, mock execution. **Real-money trading is disabled** and refused at the API and the signer. Simulated results are not predictions of live performance.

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

## Landing page on GitHub Pages

`scripts/build-pages.sh` exports the landing page alone as static files (`apps/web/out`), and
`.github/workflows/pages.yml` publishes it. The studio itself needs the Rust API, so on Pages its
buttons lead to a "Run it locally" section. One-time setup: repository **Settings → Pages → Source: GitHub Actions**.

## Commands
| Command | What it does |
|---|---|
| `pnpm dev` | API + web app for local use |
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
- **Deployment Center** — rehearsal review of an exact revision, budget and limits; live activation always refused.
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
crates/api          Axum control API, JSONL journal, jobs, demo sessions
crates/bench        seed / bench / evals CLI
```
Decisions and deviations from the spec: [`docs/decisions/`](docs/decisions). Status and acceptance matrix: [`docs/STATUS.md`](docs/STATUS.md).

## Docs
[Implementation plan](docs/IMPLEMENTATION_PLAN.md) · [Status](docs/STATUS.md) · [Integration checklist](docs/INTEGRATION_CHECKLIST.md) · [Security](docs/SECURITY.md) · [Risk policy](docs/RISK_POLICY.md) · [Data contract](docs/DATA_CONTRACT.md) · [Benchmarks](docs/BENCHMARKS.md) · [Runbooks](docs/runbooks)

## Not financial advice
This software is a research and education tool. It does not guarantee profits, it does not provide investment advice, and nothing in it has been reviewed for regulatory compliance.
