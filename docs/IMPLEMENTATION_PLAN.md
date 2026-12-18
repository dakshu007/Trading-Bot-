# Implementation plan

Source of truth: [`CLAUDE.md`](../CLAUDE.md) (product & engineering spec). Status per item lives in [`STATUS.md`](STATUS.md).

## Principles applied
AI proposes → deterministic engine evaluates → risk engine vetoes → user authorizes. One strategy representation, one evaluator, one engine loop for replay, demo paper and (future) live. No executable user/LLM code. Synthetic data labelled everywhere. Live trading off and refused at API and signer.

## Milestones
| ID | Scope | Depends on | Acceptance | State |
|---|---|---|---|---|
| A | Workspace, strict typing, design tokens, app shell, landing page, fixtures, mock model, persistence, startup scripts | — | OPS-01, UX-01 | done (CI workflow not yet added) |
| B | Strategy schema + compiler + evaluator, indicators, replay, risk reservations, simulator, ledger, metrics, Studio flow, paper session, versions, traces | A | UX-02..04, ENG-01..03, SIM-01..04, RISK-01..02, OBS-01 | done (see STATUS for per-test state) |
| C | Market explorer, backtest lab, cost/latency models, paper lifecycle, trace view, version compare, optimization with holdout, exports, benchmark CLI, operations view | B | OPT-01, OBS-02, ENG-04 | largely done; Parquet datasets, shared feature store, walk-forward schedules pending |
| D | Model routing, prompts, eval corpus + harness, Model Lab, streaming protocol, injection tests | B | AI-01, AI-02, SEC-03 | mock done; real provider, repair loop, budgets/caching pending |
| E | Mock wallet UX, deployment rehearsal, durable stop, audit, tenant isolation, security docs, load tests | B, C | RISK-02, SEC-01, SEC-04 | rehearsal/stop/isolation done; wallet UX, signer auth/revocation (SEC-05), crash-recovery of intents (RISK-03), soak pending |
| F | Real integrations (Anthropic, market data, historical data, sandbox signing) | owner go-ahead + credentials | contract tests, real evals | not started (by design) |
| G | Limited production pilot | independent review, legal, explicit approval | — | not started (by design) |

## Key risks
- **Simulation realism:** constant-product fills on synthetic pools are an approximation; results must never be read as expected live returns. Mitigation: conservative/base/optimistic cost profiles, labels on every screen and export.
- **Strategy fan-out cost:** per-strategy feature state saturates at ~100 strategies × 10k ev/s (BENCHMARKS.md). Mitigation: shared per-instrument feature store + dependency index (next).
- **Persistence:** JSONL journal is single-process (ADR 0002). Mitigation: Postgres migration before multi-user use.
- **Contract drift Rust↔TS:** hand-written types (ADR 0003). Mitigation: generated types + OpenAPI.
- **Wallet delegation model** for unattended live trading is an open design question (spec §10.3); live stays disabled until it is resolved and reviewed.
