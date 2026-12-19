# Integration checklist (owner decisions, later phases)

Nothing here is needed to run the local demo. Each item blocks a specific later capability.

| # | Item | Blocks | State |
|---|---|---|---|
| 1 | Product brand, logo, domain, preferred theme (working name "AI Trading Studio" is configurable in `apps/web/src/lib/brand.ts`) | public launch | open |
| 2 | Market-data provider + subscribed venues; event ordering/finality semantics; licence | live-data paper (V1.1) | **partial** — free GeckoTerminal REST adapter (opt-in, polled, no key, attribution shown). Paid/streaming provider and licence still open |
| 3 | Historical dataset source, coverage, usage rights; Parquet layout + manifests | research on real data | open |
| 4 | Target machines/region, throughput, concurrent strategy count | performance targets | open — baseline in BENCHMARKS.md |
| 5 | Anthropic account: model availability (`claude-opus-5-5`, `claude-sonnet-5-5`, `claude-haiku-5-5`), structured output, streaming, rate limits, budgets; key configured outside source control | real assistant, real Model Lab evals | open — provider returns `unavailable` |
| 6 | Supported quote assets, venues, token-program variants; quote/build/submit/reconcile adapters + security review | any execution beyond simulation | open — devnet memo-only signing rehearsal exists; no swap building |
| 7 | Wallet authorization/signing mechanism, delegation limits, revocation, custody model; independent security review | live trading | open — read-only wallet watch + Phantom address connect (never signs) only |
| 8 | Jurisdiction, terms, risk disclosures, legal/compliance review, data retention | real-money operation, performance marketing | open |
| 9 | Evidence standard for any public speed or performance comparison | marketing claims | open — no comparative claims made |
| 10 | Production auth (users, sessions, CSRF, roles), secret manager, TLS, backups | any non-local deployment | open |
| 11 | PostgreSQL deployment + migrations (replacing the JSONL journal) | multi-user / durability | open (ADR 0002) |
| 12 | Solana RPC provider for mainnet reads (public endpoint is rate-limited; a keyed provider goes in `SOLANA_RPC_URL` in an untracked `.env`) | reliable wallet watch | partial — public endpoint works |
| 13 | Devnet SOL for the sandbox signer key (`faucet.solana.com`, address shown in Deployments) | devnet rehearsal from your machine | owner action |
