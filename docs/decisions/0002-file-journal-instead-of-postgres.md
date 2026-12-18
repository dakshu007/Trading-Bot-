# ADR 0002 — File journal instead of PostgreSQL for V1-local

**Status:** accepted for the local demo · revisit at Milestone C/E

The API persists control-plane records (strategies, immutable versions, run metadata, deployments/rehearsals, emergency-stop state, audit events) as one JSON object per line in `DATA_DIR/journal.jsonl`, `fsync`ed per record (`File::sync_data`). Large run results are stored as `DATA_DIR/runs/<id>.json`. On start the journal is replayed to rebuild state. `DATA_DIR=:memory:` disables persistence (tests, e2e).

**Why:** the spec requires no paid or external infrastructure for local development, and the container has no Postgres. A journal gives the properties the demo needs — append-only history, durable emergency stop across restarts (tested: `risk02_emergency_stop_is_durable_across_restart`) — with zero dependencies.

**Limits (honest):** single process only, no concurrent writers, no indexes, no migrations, whole-journal replay at start, no backup tooling. Paper sessions and their virtual ledgers are in-memory and are lost on restart (they are demo replays and can be recreated deterministically). The spec's PostgreSQL schema (§13.1) remains the target; `migrations/postgres` is not yet written.
