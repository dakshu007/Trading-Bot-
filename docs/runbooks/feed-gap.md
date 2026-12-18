# Runbook — feed disconnect or gap

**Today (fixture only):** the fixture injects one 25 s outage on `fixture-pumpswap`. The engine marks the venue in-gap, every feature for its instruments reads **Unknown**, entries are denied with `FeedGap`, exits for that venue are held (no valid quote), positions are flagged stale. Operations shows a warning alert; the paper session shows a banner.

**When a real feed exists:**
1. Confirm in Operations: ingestion lag, last cursor, `FeedHealth` events.
2. Do not resume entries until the gap is backfilled or explicitly marked unrecoverable in the dataset manifest.
3. If positions are open in the affected venue, decide on closure only with a fresh, valid quote.
4. Record the incident and the missing interval in the manifest (`missingIntervals`).
