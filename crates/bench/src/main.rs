//! Reproducible engine + replay benchmark CLI, fixture seeding and mock evals.
//!
//!   studio-bench seed     write the synthetic fixture manifest + sample events
//!   studio-bench bench    run benchmarks, write docs/bench/latest.json
//!   studio-bench evals    run the mock eval corpus, write docs/evals/mock-report.json
//!
//! All numbers are local, in-process measurements on synthetic data. They are
//! not on-chain execution latency and say nothing about live fills.

use anyhow::Result;
use serde_json::{json, Value};
use std::io::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};
use studio_engine::{run_backtest, Engine, RunConfig};
use studio_indicators::FeatureStore;
use studio_market_data::{generate, Dataset, FixtureConfig};
use studio_strategy::compile::parse_doc as parse_doc_value;
use studio_strategy::eval::{eval_fast, update_crossovers, EvalScratch, Tri};
use studio_strategy::{compile, CompileContext};

fn main() -> Result<()> {
    let cmd = std::env::args().nth(1).unwrap_or_else(|| "bench".into());
    let quick = std::env::args().any(|a| a == "--quick");
    match cmd.as_str() {
        "seed" => seed(),
        "bench" => bench(quick),
        "evals" => evals(),
        other => {
            eprintln!("unknown command `{other}`; use seed | bench [--quick] | evals");
            std::process::exit(2);
        }
    }
}

fn root() -> std::path::PathBuf {
    // crates/bench → repo root
    let here = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    here.parent()
        .and_then(|p| p.parent())
        .map(|p| p.to_path_buf())
        .unwrap_or(here)
}

fn seed() -> Result<()> {
    let ds = generate(&FixtureConfig::default());
    let again = generate(&FixtureConfig::default());
    anyhow::ensure!(
        ds.manifest.hash == again.manifest.hash,
        "fixture generation is not deterministic"
    );
    let dir = root().join("fixtures/market");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(
        dir.join("manifest.json"),
        serde_json::to_string_pretty(&json!({
            "manifest": ds.manifest,
            "venues": ds.venues,
            "instruments": ds.instruments,
        }))?,
    )?;
    let mut f = std::fs::File::create(dir.join("sample-events.jsonl"))?;
    for ev in ds.events.iter().take(500) {
        writeln!(f, "{}", serde_json::to_string(ev)?)?;
    }
    println!(
        "SYNTHETIC fixture `{}` — {} events, {} instruments, hash {}",
        ds.manifest.id, ds.manifest.event_count, ds.manifest.instrument_count, ds.manifest.hash
    );
    println!("wrote fixtures/market/manifest.json and fixtures/market/sample-events.jsonl (first 500 events)");
    println!("The full dataset is regenerated deterministically in-process from the seed; it is not stored.");
    Ok(())
}

fn evals() -> Result<()> {
    let cfg = studio_ai::ModelConfig {
        provider: "mock".into(),
        opus: "claude-opus-5-5".into(),
        sonnet: "claude-sonnet-5-5".into(),
        haiku: "claude-haiku-5-5".into(),
    };
    let corpus =
        studio_ai::evals::load_corpus(studio_ai::evals::CORPUS_V1).map_err(anyhow::Error::msg)?;
    let rep = studio_ai::evals::run_eval(&studio_ai::mock::MockModelProvider, &cfg, &corpus);
    let dir = root().join("docs/evals");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(
        dir.join("mock-report.json"),
        serde_json::to_string_pretty(&rep)?,
    )?;
    println!(
        "MOCK provider: {}/{} cases passed, {} hard failures. {}",
        rep.passed, rep.total, rep.hard_failures, rep.disclaimer
    );
    println!(
        "Real model rows: NOT_RUN (no provider configured). Wrote docs/evals/mock-report.json"
    );
    Ok(())
}

// ----------------------------------------------------------------- stats

fn pctl(sorted: &[u64], p: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let i = ((p / 100.0) * (sorted.len() as f64 - 1.0)).round() as usize;
    sorted[i.min(sorted.len() - 1)]
}

fn summarize(name: &str, mut v: Vec<u64>) -> Value {
    v.sort_unstable();
    let n = v.len();
    json!({
        "name": name, "samples": n,
        "p50Ns": pctl(&v, 50.0), "p95Ns": pctl(&v, 95.0), "p99Ns": pctl(&v, 99.0),
        "p999Ns": if n >= 10_000 { Some(pctl(&v, 99.9)) } else { None },
        "maxNs": v.last().copied().unwrap_or(0),
        "meanNs": if n > 0 { v.iter().map(|x| *x as u128).sum::<u128>() / n as u128 } else { 0 },
    })
}

fn fmt_ns(ns: u64) -> String {
    if ns < 1_000 {
        format!("{ns} ns")
    } else if ns < 1_000_000 {
        format!("{:.2} µs", ns as f64 / 1e3)
    } else {
        format!("{:.2} ms", ns as f64 / 1e6)
    }
}

fn row(v: &Value) -> String {
    format!(
        "| {} | {} | {} | {} | {} | {} |",
        v["name"].as_str().unwrap_or(""),
        v["samples"],
        fmt_ns(v["p50Ns"].as_u64().unwrap_or(0)),
        fmt_ns(v["p99Ns"].as_u64().unwrap_or(0)),
        v["p999Ns"]
            .as_u64()
            .map(fmt_ns)
            .unwrap_or_else(|| "n/a".into()),
        fmt_ns(v["maxNs"].as_u64().unwrap_or(0))
    )
}

// ----------------------------------------------------------------- environment

fn env_info() -> Value {
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let cpu = read("/proc/cpuinfo")
        .lines()
        .find(|l| l.starts_with("model name"))
        .and_then(|l| l.split(':').nth(1))
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "unknown".into());
    let mem_kb: u64 = read("/proc/meminfo")
        .lines()
        .find(|l| l.starts_with("MemTotal"))
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let cmd = |c: &str, a: &[&str]| {
        std::process::Command::new(c)
            .args(a)
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default()
    };
    json!({
        "cpu": cpu,
        "logicalCpus": std::thread::available_parallelism().map(|n| n.get()).unwrap_or(0),
        "memoryGiB": (mem_kb as f64 / 1_048_576.0 * 10.0).round() / 10.0,
        "os": format!("{} {}", std::env::consts::OS, read("/proc/sys/kernel/osrelease").trim()),
        "arch": std::env::consts::ARCH,
        "rustc": cmd("rustc", &["-V"]),
        "profile": if cfg!(debug_assertions) { "debug (NOT representative)" } else { "release (lto=thin, codegen-units=1)" },
        "virtualized": read("/proc/cpuinfo").contains("hypervisor"),
        "note": "Shared cloud container; other tenants may add noise. Single run, no CPU pinning.",
    })
}

// ----------------------------------------------------------------- benches

fn twenty_predicate_doc() -> Value {
    let mut children = vec![];
    for w in [10_000, 30_000, 60_000, 300_000, 900_000] {
        children.push(json!({"op":"gte","left":{"feature":"swap_count","windowMs":w},"right":{"type":"count","value":0}}));
        children.push(json!({"op":"gte","left":{"feature":"volume_quote","windowMs":w},"right":{"type":"quote_atomic","value":"0"}}));
        children.push(json!({"op":"gte","left":{"feature":"buy_count","windowMs":w},"right":{"type":"count","value":0}}));
    }
    for w in [60_000, 300_000, 900_000] {
        children.push(json!({"op":"gte","left":{"feature":"unique_traders","windowMs":w},"right":{"type":"count","value":0}}));
    }
    children.push(json!({"op":"gte","left":{"feature":"return","windowMs":300_000},"right":{"type":"bps","value":-10000}}));
    children.push(json!({"op":"gte","left":{"feature":"liquidity_quote"},"right":{"type":"quote_atomic","value":"0"}}));
    json!({
        "schemaVersion": 1, "name": "Bench: 20 predicates",
        "universe": {"venues": ["fixture-meteora","fixture-pumpfun","fixture-pumpswap"], "quoteAssets": ["SOL"]},
        "entry": {"op": "all", "children": children},
        "sizing": {"kind": "fixed_quote", "amountAtomic": "100000000"},
        "exits": {"stopLossBps": 500, "takeProfitBps": 1000, "maxHoldMs": 600000},
        "limits": {"maxOpenPositions": 1, "maxOrderQuoteAtomic": "100000000", "maxSlippageBps": 300, "maxDataAgeMs": 30000, "cooldownMs": 60000},
        "costProfileId": "fixture-cost-v1"
    })
}

fn bench_rule_eval(ds: &Dataset, iters: usize) -> Result<Value> {
    let doc = parse_doc_value(&twenty_predicate_doc()).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let c = compile(&doc, &CompileContext::default()).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let mut fs = FeatureStore::new(&c.features, &ds.instruments);
    for ev in &ds.events {
        fs.on_event(ev);
    }
    let now = ds.manifest.interval_end_ms - 1;
    // pick the most active instrument
    let mut counts = vec![0u32; ds.instruments.len()];
    for ev in &ds.events {
        if (ev.inst as usize) < counts.len() {
            counts[ev.inst as usize] += 1;
        }
    }
    let inst = counts
        .iter()
        .enumerate()
        .max_by_key(|(_, c)| **c)
        .map(|(i, _)| i as u32)
        .unwrap_or(0);
    let idxs: Vec<u16> = (0..c.features.len() as u16).collect();
    let mut values = Vec::new();
    fs.fill(inst, &idxs, now, &mut values);
    let mut scratch = EvalScratch {
        cross: vec![Tri::Unknown; c.crossover_slots as usize],
    };
    let mut prev = vec![None; c.crossover_slots as usize];
    update_crossovers(&c.entry, &values, &mut prev, &mut scratch);
    let r = eval_fast(&c.entry, &values, &scratch);
    anyhow::ensure!(
        r == Tri::True,
        "bench predicates must all evaluate True (no short-circuit), got {r:?}"
    );
    // batch mean (no timer overhead)
    let t = Instant::now();
    let mut acc = 0u32;
    for _ in 0..iters {
        acc += (std::hint::black_box(eval_fast(
            std::hint::black_box(&c.entry),
            std::hint::black_box(&values),
            &scratch,
        )) == Tri::True) as u32;
    }
    let batch_mean = t.elapsed().as_nanos() as f64 / iters as f64;
    std::hint::black_box(acc);
    // per-call samples (includes ~20-40 ns of timer overhead)
    let n = iters.min(1_000_000);
    let mut samples = Vec::with_capacity(n);
    for _ in 0..n {
        let t = Instant::now();
        std::hint::black_box(eval_fast(
            std::hint::black_box(&c.entry),
            std::hint::black_box(&values),
            &scratch,
        ));
        samples.push(t.elapsed().as_nanos() as u64);
    }
    let mut s = summarize("rule-only eval, 20 precompiled predicates", samples);
    s["batchMeanNs"] = json!(batch_mean);
    s["predicates"] = json!(20);
    s["features"] = json!(c.features.len());
    s["note"] = json!("Per-call samples include Instant::now() overhead; batchMeanNs does not. Features precomputed; evaluation only.");
    Ok(s)
}

fn bench_features(ds: &Dataset) -> Result<Value> {
    // union of all template features → realistic feature set, updated once per event
    let mut keys = vec![];
    for t in studio_strategy::templates::templates() {
        let c =
            compile(&t.doc, &CompileContext::default()).map_err(|e| anyhow::anyhow!("{e:?}"))?;
        for k in c.features {
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
    }
    let mut fs = FeatureStore::new(&keys, &ds.instruments);
    let t = Instant::now();
    for ev in &ds.events {
        fs.on_event(ev);
    }
    let el = t.elapsed();
    Ok(json!({
        "name": "normalized event → incremental feature update",
        "events": ds.events.len(), "features": keys.len(),
        "wallMs": el.as_secs_f64() * 1e3,
        "eventsPerSec": ds.events.len() as f64 / el.as_secs_f64(),
        "note": "Single thread, all template features (rolling windows + candle indicators) updated per event. Events are pre-decoded in memory.",
    }))
}

fn bench_replay(ds: Arc<Dataset>) -> Result<Vec<Value>> {
    let mut out = vec![];
    for t in studio_strategy::templates::templates() {
        let c =
            compile(&t.doc, &CompileContext::default()).map_err(|e| anyhow::anyhow!("{e:?}"))?;
        let w = Instant::now();
        let r = run_backtest(ds.clone(), c, RunConfig::default(), None, None)
            .map_err(anyhow::Error::msg)?;
        let el = w.elapsed().as_secs_f64();
        let dur = (ds.manifest.interval_end_ms - ds.manifest.interval_start_ms) as f64 / 1000.0;
        out.push(json!({
            "strategy": t.id, "events": ds.events.len(), "wallMs": el * 1e3,
            "eventsPerSec": ds.events.len() as f64 / el, "speedupVsRealTime": dur / el,
            "trades": r.metrics.closed_trades, "intents": r.counters.intents, "decisionsHash": r.hashes.decisions,
            "stageLatency": r.latency,
        }));
    }
    Ok(out)
}

/// Open-loop load: events are *scheduled* at a fixed rate; latency is measured
/// from the scheduled arrival to the end of processing by all N strategy
/// engines, so backlog (coordinated omission) shows up in the tail.
fn bench_open_loop(ds: Arc<Dataset>, strategies: usize, rate: u64, seconds: f64) -> Result<Value> {
    let tpls = studio_strategy::templates::templates();
    let mut engines = Vec::with_capacity(strategies);
    for i in 0..strategies {
        let c = compile(&tpls[i % tpls.len()].doc, &CompileContext::default())
            .map_err(|e| anyhow::anyhow!("{e:?}"))?;
        let cfg = RunConfig {
            seed: 1000 + i as u64,
            skip_trace_every: 50_000,
            max_traces: 200,
            ..RunConfig::default()
        };
        engines.push(Engine::new(ds.clone(), c, cfg).map_err(anyhow::Error::msg)?);
    }
    let n = ((rate as f64 * seconds) as usize).min(ds.events.len());
    let period = Duration::from_nanos(1_000_000_000 / rate);
    let mut lat = Vec::with_capacity(n);
    let start = Instant::now();
    let mut saturated = false;
    let mut processed = 0usize;
    for (i, ev) in ds.events.iter().take(n).enumerate() {
        let scheduled = start + period * i as u32;
        while Instant::now() < scheduled {
            std::hint::spin_loop();
        }
        for e in engines.iter_mut() {
            e.step(ev);
        }
        let l = Instant::now().duration_since(scheduled);
        lat.push(l.as_nanos() as u64);
        processed += 1;
        if l > Duration::from_secs(2) {
            saturated = true;
            break;
        }
    }
    let wall = start.elapsed().as_secs_f64();
    let achieved = processed as f64 / wall;
    let p50 = {
        let mut c = lat.clone();
        c.sort_unstable();
        pctl(&c, 50.0)
    };
    // backlog: can't sustain the offered rate, or the median event waits longer than one period
    if achieved < rate as f64 * 0.98 || p50 > period.as_nanos() as u64 {
        saturated = true;
    }
    let mut s = summarize(
        &format!("{strategies} strategies @ {rate} ev/s (open loop)"),
        lat,
    );
    s["strategies"] = json!(strategies);
    s["targetRate"] = json!(rate);
    s["achievedRate"] = json!(achieved);
    s["saturated"] = json!(saturated);
    s["fanOut"] = json!("every strategy engine evaluates every event; no shared feature state across strategies yet");
    Ok(s)
}

fn bench_journal(dir: &std::path::Path, n: usize) -> Result<Value> {
    std::fs::create_dir_all(dir)?;
    let p = dir.join("bench-journal.jsonl");
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&p)?;
    let rec = json!({"kind":"intent","id":"ord_000001","deployment":"bench","strategyHash":"sha256:0000","cursor":123456,"ordinal":1,"amountAtomic":"1000000000","reservation":"res_000001","tMs":1767225600000u64}).to_string();
    let mut s = Vec::with_capacity(n);
    for _ in 0..n {
        let t = Instant::now();
        f.write_all(rec.as_bytes())?;
        f.write_all(b"\n")?;
        f.sync_data()?;
        s.push(t.elapsed().as_nanos() as u64);
    }
    drop(f);
    let _ = std::fs::remove_file(&p);
    let mut v = summarize("durable intent append (write + fdatasync)", s);
    v["recordBytes"] = json!(rec.len() + 1);
    v["path"] = json!(dir.display().to_string());
    v["note"] = json!("Local container filesystem; durability semantics depend on the underlying storage and are not verified here.");
    Ok(v)
}

fn bench(quick: bool) -> Result<()> {
    if cfg!(debug_assertions) {
        eprintln!("WARNING: debug build — run `cargo run --release -p studio-bench -- bench` for representative numbers.");
    }
    let started = Instant::now();
    let env = env_info();
    println!("# AI Trading Studio — local engine benchmarks (synthetic data)\n");
    println!("Environment: {}\n", env);
    let ds = Arc::new(generate(&FixtureConfig::default()));
    let heavy = Arc::new(generate(&FixtureConfig {
        activity_scale: if quick { 2.0 } else { 6.0 },
        ..FixtureConfig::default()
    }));
    println!(
        "Fixtures: base {} events (hash {}), load {} events (hash {})\n",
        ds.events.len(),
        ds.manifest.hash,
        heavy.events.len(),
        heavy.manifest.hash
    );

    let rule = bench_rule_eval(&ds, if quick { 200_000 } else { 5_000_000 })?;
    println!("| benchmark | samples | p50 | p99 | p99.9 | max |\n|---|---|---|---|---|---|");
    println!("{}", row(&rule));
    let journal = bench_journal(&root().join(".data"), if quick { 500 } else { 5_000 })?;
    println!("{}", row(&journal));

    let rates: Vec<(usize, u64)> = if quick {
        vec![(1, 10_000), (10, 10_000)]
    } else {
        vec![
            (1, 10_000),
            (1, 50_000),
            (10, 10_000),
            (100, 1_000),
            (100, 10_000),
            (1000, 1_000),
        ]
    };
    let mut loads = vec![];
    for (n, r) in rates {
        let secs = if quick { 1.0 } else { 3.0 };
        let v = bench_open_loop(heavy.clone(), n, r, secs)?;
        println!(
            "{}  achieved {:.0} ev/s{}",
            row(&v),
            v["achievedRate"].as_f64().unwrap_or(0.0),
            if v["saturated"].as_bool() == Some(true) {
                "  ⚠ SATURATED"
            } else {
                ""
            }
        );
        loads.push(v);
    }

    let feats = bench_features(&heavy)?;
    println!(
        "\nFeature update throughput: {:.0} events/s over {} events, {} features",
        feats["eventsPerSec"].as_f64().unwrap_or(0.0),
        feats["events"],
        feats["features"]
    );
    let replay = bench_replay(ds.clone())?;
    for r in &replay {
        println!(
            "Replay `{}`: {:.0} events/s, {:.0}× real time, {} trades",
            r["strategy"].as_str().unwrap_or(""),
            r["eventsPerSec"].as_f64().unwrap_or(0.0),
            r["speedupVsRealTime"].as_f64().unwrap_or(0.0),
            r["trades"]
        );
    }

    let out = json!({
        "label": "Local in-process engine benchmarks on SYNTHETIC data. Not on-chain execution latency; not a competitive claim.",
        "generatedAtUnixMs": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0),
        "quick": quick,
        "environment": env,
        "fixtures": {"base": {"hash": ds.manifest.hash, "events": ds.events.len()}, "load": {"hash": heavy.manifest.hash, "events": heavy.events.len(), "activityScale": if quick { 2.0 } else { 6.0 }}},
        "ruleEval": rule,
        "journal": journal,
        "openLoop": loads,
        "featureThroughput": feats,
        "replay": replay,
        "totalWallMs": started.elapsed().as_millis() as u64,
    });
    let dir = root().join("docs/bench");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("latest.json"), serde_json::to_string_pretty(&out)?)?;
    println!("\nwrote docs/bench/latest.json");
    Ok(())
}
