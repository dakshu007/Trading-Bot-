# Status — 2026-12-19

**Build:** local demo, Milestones A + B complete, most of C, mock-only D, partial E, first V1.1 integrations (opt-in). Real trading disabled.

- `pnpm dev` (default): offline, synthetic data only, no external calls.
- **Settings → Integrations** (opt-in, no restart): the same integrations, switchable at runtime with optional CoinGecko key / custom RPC URL; each change verified against the real service before it applies. Live-verified here: GeckoTerminal, mainnet RPC, devnet signer. CoinGecko keyed endpoints: NOT_RUN (host unreachable from the build environment); a failed check changes nothing.
- `pnpm dev:live` (opt-in): real Solana trades from the free GeckoTerminal API feed **Live paper** sessions (simulated fills, virtual funds); read-only Solana RPC (network status, watch any public address); a **devnet-only** sandbox signer for a sign → send → confirm rehearsal. See [ADR 0006](decisions/0006-free-live-integrations.md).

## Verified commands (this session, clean results)
| Command | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets -- -D warnings` | pass |
| `cargo test --workspace` | **83 passed, 0 failed, 3 ignored** (ignored = network contract tests, run manually) |
| `pnpm --filter @studio/web typecheck` | pass |
| `pnpm --filter @studio/web build` (inside `pnpm e2e`) | pass |
| `pnpm e2e` (Playwright, production build, desktop + Pixel 7) | **31 passed, 0 failed** |
| `pnpm evals` | mock 60/60, 0 hard failures (plumbing only — not model quality) |
| `pnpm bench` | ran; results in [BENCHMARKS.md](BENCHMARKS.md) |
| network contract tests (`cargo test -p studio-adapters -- --ignored`) | run manually 2026-12-19: GeckoTerminal trending ✔ (later runs hit HTTP 429 from the shared cloud IP); devnet read ✔; devnet `simulateTransaction` accepted our signature and rejected a tampered one ✔ |
| live end-to-end (`pnpm dev:live`, manual) | 2 real pools, 1,400 real swaps ingested, warm-up honoured, one simulated entry with full order lifecycle and trace; devnet rehearsal correctly blocked by `insufficient_devnet_sol` (faucet refuses this cloud IP) |
| `pnpm seed` | deterministic; manifest hash `sha256:6be6a46c…4154d` |

## Acceptance matrix (spec §15)
| ID | State | Evidence |
|---|---|---|
| UX-01 | PASS | e2e `landing.spec` (desktop + mobile): no key/wallet, demo label, CTA → studio |
| UX-02 | PASS | e2e `journey.spec` prompt → proposal → accept → confirm assumptions → save → backtest results; API `assistant_streams_validated_proposal` |
| UX-03 | PASS | e2e unsupported request (leverage, social data) → refusal, no proposal; 60-case corpus incl. ambiguous/unsupported/injection |
| UX-04 | PASS | API `ux04_strategy_versions_are_immutable_and_diffed` (identical content → 409, new revision, diff) |
| UX-05 | PARTIAL | e2e: 10 product routes render on Pixel 7 with no overflow/errors, persistent stop reachable. Full keyboard-only walkthrough and screen-reader audit NOT_RUN |
| ENG-01 | PASS | engine `replay_is_deterministic`, API `backtest_job_runs_and_is_deterministic` (identical decision + ledger hashes) |
| ENG-02 | PASS | indicators: reference values, warm-up, idle expiry, feed gap → Unknown, no candle lookahead; strategy crossover test |
| ENG-03 | PASS | strategy: unknown fields/ops/features/units, contradictions, resource exhaustion; API `eng03_invalid_strategy_rejected` |
| ENG-04 | PARTIAL | engine `eng04_duplicates_and_late_events_are_dropped_deterministically`; gap marking tested. Corrections/forks NOT_RUN (no such events in fixture) |
| ENG-05 | PASS | risk `reservations_cannot_exceed_limits`; one active intent per instrument |
| SIM-01 | PASS | simulator `hand_calculated_constant_product_fill`, engine `hand_calculated_round_trip` |
| SIM-02 | PASS | simulator `slippage_expiry_and_fees`, `seeded_failures_are_reproducible`; cost profiles conservative/base/optimistic |
| SIM-03 | PASS | e2e paper session virtual account; sessions are independent engines |
| SIM-04 | PASS | e2e "Demo replay" label; API exports labelled SYNTHETIC; synthetic notice on every data page. Live sessions are labelled **Live paper** with source, attribution, feed lag and "simulated fills" on every view |
| RISK-01 | PASS | risk: exposure/funds, stale data/cooldown/stops, drawdown/daily loss/slippage, tighten |
| RISK-02 | PASS | API `risk02_emergency_stop_is_durable_across_restart`; e2e emergency stop UI |
| RISK-03 | NOT_RUN | No durable intent journal in the engine yet (orders are simulated in-process); crash-between-stages recovery not implemented |
| SEC-01 | PASS | API `sec01_tenant_isolation` (strategies, versions, backtests, paper sessions; guessed IDs → 404) |
| SEC-02 | PARTIAL | No secrets exist in repo/UI/exports by construction; no automated secret scanner run |
| SEC-03 | PARTIAL | Mock refuses injection/override prompts (corpus); no AI tool can execute. Real-model injection testing NOT_RUN |
| SEC-04 | PASS | API `sec04_live_activation_always_refused`, engine live refusal, e2e activation via web proxy → 403 |
| SEC-05 | PARTIAL | Devnet sandbox signer: refuses non-devnet clusters (genesis hash), emergency stop, live mode, unrehearsed deployments, any non-memo/multi-signer/writable transaction (`studio-adapters` signer tests). Production wallet authorization/revocation NOT_RUN (not designed) |
| OBS-01 | PASS | Every simulated order links to its decision trace (event, rule results, features, risk, fills) — engine traces + Backtest/Trades UI |
| OBS-02 | PASS | `pnpm bench` outputs hardware, fixture hashes, stage timings, saturation |
| AI-01 | PARTIAL | Routing profiles tested (`routing_is_explicit_and_overridable`), streaming + cancel in UI. Timeout/malformed-output/bounded-repair paths NOT_RUN (mock never fails) |
| AI-02 | PASS (mock) | Frozen 60-case corpus + repeatable report; real model rows NOT_RUN and labelled so |
| OPT-01 | PASS | engine `optimization_never_touches_holdout_during_selection`; UI shows baseline comparison |
| OPS-01 | PASS | `pnpm install && pnpm dev` from clean state; `pnpm seed` deterministic |

## Known limitations / next tasks (priority order)
1. **Shared feature store + strategy dependency index** — engine saturates at 100 strategies × 10k ev/s (BENCHMARKS.md).
2. **Durable order-intent journal + crash recovery** (RISK-03) and engine-side reconciliation.
3. **PostgreSQL persistence + migrations** replacing the JSONL journal; persist paper sessions.
4. **Generated TS contracts + OpenAPI** (ADR 0003); `trader` field should be a string over JSON.
5. Real Anthropic provider behind the existing `ModelProvider` trait, with timeouts, bounded repair, budgets; then real Model Lab runs.
6. Rule editor: nested AND/OR groups and exit expressions are read-only in the UI; version diff is rule/policy-line granular, not value-level.
7. Walk-forward schedules (currently single train/validation/holdout split); purge/embargo.
8. Accessibility audit (keyboard-only, screen reader), light theme, UI latency instrumentation.
9. Live data: GeckoTerminal is polled (30–80 s lag, rate-limited, reserves estimated). A streaming provider (Yellowstone gRPC or parsed WebSocket feed) is needed for low-latency paper trading.
10. Live paper sessions are in memory only (lost on API restart).
11. Wallet design, venue execution adapters, security review — owner-gated (INTEGRATION_CHECKLIST.md).
