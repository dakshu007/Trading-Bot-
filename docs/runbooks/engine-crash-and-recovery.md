# Runbook — API/engine crash and restart

1. Restart: `pnpm api` (or `./target/release/studio-api`). The journal (`DATA_DIR/journal.jsonl`) is replayed: strategies, versions, completed runs, rehearsals, audit and **emergency-stop state** come back.
2. Demo-replay paper sessions are in memory and are **not** restored (documented limitation, ADR 0002). Recreate them; results are deterministic for the same version, capital and seed.
3. If the journal has a torn last line (crash mid-write), startup logs a warning and skips that line (`journal line N unreadable`); inspect before deleting anything.
4. Never "fix" state by editing the journal by hand; append a correction instead (future tooling).
