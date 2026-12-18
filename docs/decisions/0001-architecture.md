# ADR 0001 — Modular monolith: Rust engine + Axum API + Next.js web

**Status:** accepted · 2026-12-18

## Decision
- Cargo workspace of small crates (`domain`, `strategy`, `indicators`, `market-data`, `risk`, `simulator`, `ledger`, `engine`, `ai`, `api`, `bench`). The engine is a library; the API embeds it for replay jobs and demo paper sessions. A separate engine process can be split out later without changing the crate boundaries.
- One evaluator (`studio_strategy::eval`) and one engine loop (`studio_engine::Engine::step`) are used by backtests, demo-replay paper sessions, the optimizer and the benchmark. Only the clock source, the event pacing and `Mode` differ.
- The web app is Next.js 16 (App Router) + React 19 + Tailwind 4, talking to the API through a same-origin rewrite (`/api/v1/* → 127.0.0.1:8787/v1/*`).
- No Kafka, Redis, Kubernetes or second database. Nothing in V1 has a measured need for them.

## Spec deviations
| Spec | Implemented | Why |
|---|---|---|
| `crates/replay`, `crates/execution`, `crates/worker`, `crates/storage` | Folded into `engine` (replay loop, order state machine), `api` (job runner, journal store) | Fewer crates while there is a single process; boundaries are modules, not crates. Split when a second consumer appears. |
| PostgreSQL persistence | Append-only JSONL journal (see ADR 0002) | No database server available/needed for the local demo. |
| Generated TS contracts (`packages/contracts`) | Hand-written TS interfaces in `apps/web/src/lib/types-*.ts` (see ADR 0003) | Avoided adding an unreviewed codegen dependency in this phase. |
| Shared feature state across strategies (spec §4.4, §11.3) | Each strategy engine owns its FeatureStore | Simpler and correct; the benchmark shows it saturates at 100 strategies × 10k ev/s. This is the first optimization target. |
