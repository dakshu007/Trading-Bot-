# Security model and current limitations

**Build status:** local demo. Real-money trading is **not implemented** and every live path is refused. This document describes what is enforced today and what is missing before any production use.

## Enforced today
| Control | Where | Tested by |
|---|---|---|
| Only `APP_MODE=demo`, `EXECUTION_PROVIDER=mock`, `SIGNER_PROVIDER=mock|devnet-sandbox`, `MARKET_DATA_PROVIDER=fixture|geckoterminal` start; anything else fails startup. `ENABLE_LIVE_TRADING=true` alone only logs a warning. | `crates/api/src/main.rs` `AppConfig::from_env` | manual |
| Live activation endpoint always returns `403 live_trading_disabled` and writes an audit event. | `routes::activate` | `sec04_live_activation_always_refused` |
| Mock signer refuses `Mode::Live` unconditionally and refuses everything during emergency stop. | `studio_engine::engine::MockSigner::authorize` | engine `live_refused_and_emergency_stop`, `sec04_*` |
| Bearer-token auth on every route except `/v1/health`; token → workspace mapping server-side (`DEV_API_TOKENS`). | `main.rs` `auth` middleware | `health_is_public_and_demo` |
| Workspace ownership checked on every object (strategies, versions, backtests, decisions, experiments, paper sessions, deployments); foreign IDs return 404. | `routes.rs`, `paper.rs` | `sec01_tenant_isolation` |
| No executable strategy code: strict JSON schema (`deny_unknown_fields`), allowlisted ops/features, bounded depth (8), nodes (64), features (24), windows (≤ 24 h). | `crates/strategy/src/compile.rs` | `eng03_invalid_strategy_rejected`, strategy unit tests |
| Optimizer may only vary allowlisted JSON pointers (exits, entry literal values, cooldown). | `crates/engine/src/optimize.rs` | engine tests |
| Emergency stop is durable server state (journal), survives restart, applies to running and new sessions; release requires explicit confirmation. | `routes::emergency_stop` | `risk02_emergency_stop_is_durable_across_restart` |
| AI cannot deploy/sign/submit: the model interface has no such tools; mock refuses requests for keys, seed phrases, guaranteed profit, live orders or risk overrides. | `crates/ai` | eval corpus (60 cases, injection + secret categories) |
| Request body limit 256 KiB; bounded string lengths on notes/reasons/names. | `main.rs`, `routes.rs` | — |
| Token metadata treated as untrusted; safety is always `Unknown`; React escapes all text (no `dangerouslySetInnerHTML` in app pages). | web | review |
| Devnet sandbox signer (opt-in): signs only after checking the RPC genesis hash is devnet, emergency stop is off, the mode is not live and the deployment was rehearsed; only single-signer, memo-program-only legacy messages with a short printable memo; never retries an unknown outcome (records `reconciliation_required`). `sendTransaction`/airdrop are crate-private. Key file is a throwaway devnet key, created `0600` under `DATA_DIR` (git-ignored). | `crates/adapters/src/signer.rs` | 15 adapter unit tests + manual devnet simulation |
| Outbound calls only when opted in, https only, fixed hosts from config, response size capped (4 MiB), timeouts, local rate limit + provider 429 backoff; addresses validated as base58 32-byte keys before use; URLs with keys are redacted in logs. | `crates/adapters` | unit tests |
| Integrations can be switched from Settings at runtime. Every enabled, changed integration is checked against the real service before it is applied (all-or-nothing). API key and RPC URL are stored only in `DATA_DIR/integrations.json` (mode 0600, git-ignored), held in a redacting `ApiKey` type, and never returned in responses, logs or audit records (audit says "key set"). Changes are refused for browser origins other than localhost. Private keys and seed phrases are never accepted; nothing here can enable real-money execution. | `crates/api/src/integrations.rs`, `crates/adapters/src/gecko.rs` | `integration_settings_validate_and_refuse_foreign_origins`, `saved_integration_secrets_never_leave_the_server`, e2e settings test |
| Wallet watch is read-only: the browser wallet is asked for its public address only; no signing request is ever made from the web app. | `components/live/LiveBits.tsx` | review |
| No secrets in repo; `.env*` ignored except `.env.example`. | `.gitignore` | review |

## Known gaps (release blockers for anything beyond local demo)
- **Auth is a dev token.** No users, sessions, CSRF protection, origin allowlist, rate limiting, or roles. The dev token is shipped in the client bundle (`NEXT_PUBLIC_STUDIO_TOKEN`) and is not a secret.
- API binds to `127.0.0.1` by default; do not expose it.
- No TLS, secret manager, SBOM, dependency/license scanning, or backup encryption.
- Wallet integration is read-only (address watch) plus a devnet-only sandbox key. There is no mainnet signing path. Wallet challenge/sign-in, delegation design and signer isolation (spec §10.3) are not started.
- No independent security review or penetration test.
- SSE/event streaming is per-request; no resumable authorized event stream (`/v1/events`) yet.
- Audit log is append-only in the journal but not tamper-evident.
