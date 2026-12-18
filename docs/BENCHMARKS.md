# Benchmarks

> **Local, in-process measurements on synthetic data.** They are not on-chain execution latency, not provider latency, and not a comparison with any other product. No "fastest" claim is made. Raw output: [`bench/latest.json`](bench/latest.json). Reproduce with `pnpm bench` (≈25 s) or `pnpm bench:quick`.

## Environment
| | |
|---|---|
| CPU | Intel(R) Xeon(R) Processor @ 2.30GHz · 4 logical CPUs (virtualized: True) |
| Memory | 15.7 GiB |
| OS | linux 6.18.44-fc-v2836 (x86_64) |
| Compiler | rustc 1.97.0 (2d8144b78 2026-07-07) |
| Build | release (lto=thin, codegen-units=1) |
| Fixtures | base `sha256:6be6a46cd3ee…` (67,220 events); load `sha256:a1e8fa2e3f53…` (374,657 events, activity ×6.0) |
| Notes | Shared cloud container (not the spec's 16-core reference machine). Single run, no CPU pinning, no warm-up discard. Expect noise in the tails. |

## Results vs. the spec's initial targets (§11.2)
| Target | Measured | Status |
|---|---|---|
| Rule-only eval, 20 precompiled predicates: p99 ≤ 100 µs | p50 123 ns, p99 127 ns, p99.9 478 ns (batch mean 109 ns) | **Met** |
| Event → decision + in-memory risk, 1 worker, p99 ≤ 1 ms at 10k ev/s with 100 strategies | 100 strategies @ 10k ev/s: **saturated** (≈8,435 ev/s sustained) | **Not met** — see below |
| Normalization + incremental features ≥ 50k ev/s | 10,584,054 ev/s (9 features, events pre-decoded) | Met for feature update only; decoding real feeds is not measured (no real feed) |
| Durable intent journal p99 ≤ 10 ms | p50 78.93 µs, p99 241.67 µs, max 2.21 ms (write + fdatasync, 189 B records) | Met on this filesystem; durability of the container storage is not verified |
| Replay ≥ 10× real time | 183,506× – 612,720× | Met |
| UI p95 action feedback ≤ 150 ms | not instrumented | NOT_RUN |
| AI first-token / valid-output distributions | mock only | NOT_RUN (no real provider) |
| 30-minute soak, restart/recovery under load | — | NOT_RUN |

## Rule evaluation
1,000,000 per-call samples of `eval_fast` over an `all` group of 20 comparisons on 20 distinct features, values precomputed so every predicate is evaluated (result `True`, no short-circuit). Per-call samples include `Instant::now()` overhead (~20–40 ns).

## Open-loop load (event → all strategies' decisions + risk)
Events from the load fixture are scheduled at a fixed rate; latency runs from the *scheduled* arrival to the end of processing by every strategy engine, so backlog shows up (no coordinated omission). 3 s per configuration. Each engine owns its feature state and evaluates every event (no shared features, no dependency index yet), so cost grows linearly with strategy count.

| Strategies | Offered ev/s | Achieved ev/s | p50 | p99 | p99.9 | max | |
|---|---|---|---|---|---|---|---|
| 1 | 10,000 | 10,000 | 729 ns | 6.02 µs | 273.66 µs | 1.59 ms | ok |
| 1 | 50,000 | 50,000 | 1.28 µs | 1.03 ms | 2.19 ms | 3.53 ms | ok |
| 10 | 10,000 | 10,000 | 4.51 µs | 716.02 µs | 1.73 ms | 2.76 ms | ok |
| 100 | 1,000 | 1,000 | 35.80 µs | 105.02 µs | n/a | 1.30 ms | ok |
| 100 | 10,000 | 8,435 | 67.41 µs | 525.68 ms | 554.26 ms | 556.81 ms | **saturated** |
| 1000 | 1,000 | 849 | 110.70 ms | 522.69 ms | n/a | 533.13 ms | **saturated** |

**Reading:** a single strategy keeps p99 in the microsecond range at 10k ev/s. 10 strategies at 10k ev/s stay under about 1 ms p99. At 100 strategies × 10k ev/s and 1,000 strategies × 1k ev/s the single worker saturates and latency becomes queueing delay. The fix is the spec's §11.3 step 2: share one feature store per instrument across strategies and index strategies by event/feature dependency, so an event only reaches strategies that subscribe to its instrument/venue. This is the top performance item in `STATUS.md`.

## Replay throughput (full engine: features, rules, risk, simulated fills, ledger, traces)
| Strategy | Events | Wall | Events/s | vs. real time | Trades |
|---|---|---|---|---|---|
| `active-liquid-momentum` | 67,220 | 58.9 ms | 1,142,153 | 183,506× | 31 |
| `rsi-oversold-bounce` | 67,220 | 17.6 ms | 3,813,615 | 612,720× | 11 |
| `ema-crossover-trend` | 67,220 | 28.1 ms | 2,393,890 | 384,618× | 13 |
| `fixture-rule-a` | 67,220 | 36.5 ms | 1,840,147 | 295,650× | 105 |

## Per-stage latency inside a replay (`active-liquid-momentum`)
| Stage | Samples | p50 | p95 | p99 | max |
|---|---|---|---|---|---|
| feature_update | 66,938 | 54 ns | 211 ns | 314 ns | 23.54 µs |
| strategy_evaluation | 66,938 | 251 ns | 1.58 µs | 2.06 µs | 135.67 µs |
| risk_check | 17,265 | 102 ns | 146 ns | 310 ns | 29.50 µs |
| event_to_decision | 66,938 | 430 ns | 1.78 µs | 2.44 µs | 135.88 µs |
