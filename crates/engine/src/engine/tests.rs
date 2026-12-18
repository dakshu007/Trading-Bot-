use super::*;
use serde_json::json;
use studio_market_data::{generate, venue_registry, DatasetManifest, FixtureConfig};
use studio_simulator::cp_out;
use studio_strategy::{compile, compile::parse_doc, templates, CompileContext};

fn compiled(v: serde_json::Value) -> Compiled {
    compile(&parse_doc(&v).unwrap(), &CompileContext::default()).unwrap()
}

fn small_ds() -> Arc<Dataset> {
    Arc::new(generate(&FixtureConfig {
        duration_ms: 60 * 60_000,
        ..Default::default()
    }))
}

#[test]
fn replay_is_deterministic() {
    let ds = small_ds();
    let t = templates::template("active-liquid-momentum").unwrap();
    let c = compile(&t.doc, &CompileContext::default()).unwrap();
    let a = run_backtest(ds.clone(), c.clone(), RunConfig::default(), None, None).unwrap();
    let b = run_backtest(ds.clone(), c.clone(), RunConfig::default(), None, None).unwrap();
    assert_eq!(a.hashes.decisions, b.hashes.decisions);
    assert_eq!(a.hashes.ledger, b.hashes.ledger);
    assert_eq!(a.metrics.end_equity_atomic, b.metrics.end_equity_atomic);
    assert_eq!(a.counters.intents, b.counters.intents);
    assert!(a.counters.evaluations > 0);
}

#[test]
fn ledger_balances_and_equity_reconcile() {
    let ds = Arc::new(generate(&FixtureConfig::default()));
    for t in templates::templates()
        .into_iter()
        .filter(|t| t.id != "fixture-rule-a")
    {
        let c = compile(&t.doc, &CompileContext::default()).unwrap();
        let mut eng = Engine::new(ds.clone(), c, RunConfig::default()).unwrap();
        for ev in ds.events.iter() {
            if !eng.step(ev) {
                break;
            }
        }
        let r = eng.result(true, false, 1);
        // every asset sums to zero across accounts
        let mut per_asset: std::collections::BTreeMap<String, i128> = Default::default();
        for b in &r.ledger_balances {
            *per_asset.entry(b.asset.clone()).or_default() += b.amount;
            if b.account == "cash" || b.account == "reserved" || b.account == "positions" {
                assert!(b.amount >= 0, "{} negative in {}", b.account, t.id);
            }
        }
        assert!(
            per_asset.values().all(|v| *v == 0),
            "unbalanced ledger for {}",
            t.id
        );
        // realized P&L equals cash change for closed trades when nothing is open or pending
        if r.open_positions.is_empty() && r.metrics.unresolved == 0 {
            let cash = r
                .ledger_balances
                .iter()
                .find(|b| b.account == "cash" && b.asset == "SOL")
                .map(|b| b.amount)
                .unwrap_or(0);
            let failed_fees: i128 = r
                .orders
                .iter()
                .filter_map(|o| match &o.outcome {
                    Some(FillOutcome::Failed { network_fee, .. }) => Some(*network_fee as i128),
                    _ => None,
                })
                .sum();
            assert_eq!(
                cash,
                10_000_000_000 + r.metrics.realized_pnl_atomic - failed_fees,
                "cash reconciliation for {}",
                t.id
            );
        }
        println!(
            "{}: trades={} intents={} blocks={} net={} pnl_bps={:.1}",
            t.id,
            r.metrics.closed_trades,
            r.counters.intents,
            r.counters.risk_blocks,
            r.metrics.net_pnl_atomic,
            r.metrics.net_return_bps
        );
    }
}

#[test]
fn live_mode_is_refused_and_emergency_stop_blocks_everything() {
    let ds = small_ds();
    let t = templates::template("active-liquid-momentum").unwrap();
    let c = compile(&t.doc, &CompileContext::default()).unwrap();
    let live = RunConfig {
        mode: Mode::Live,
        ..Default::default()
    };
    assert!(Engine::new(ds.clone(), c.clone(), live)
        .err()
        .unwrap()
        .contains("live_trading_disabled"));
    assert_eq!(
        MockSigner::authorize(Mode::Live, &StopState::default()),
        Err(ReasonCode::LiveTradingDisabled)
    );

    let mut eng = Engine::new(ds.clone(), c, RunConfig::default()).unwrap();
    eng.risk.stop.emergency = true;
    for ev in ds.events.iter() {
        eng.step(ev);
    }
    let r = eng.result(true, false, 1);
    assert_eq!(r.counters.intents, 0);
    assert!(r.orders.is_empty());
    if r.counters.entry_signals > 0 {
        assert!(r
            .traces
            .iter()
            .any(|t| t.risk.as_ref().and_then(|r| r.code) == Some(ReasonCode::EmergencyStop)));
    }
}

/// Hand-built fixture with manually derived expected fills.
#[test]
fn hand_calculated_round_trip() {
    let start = 1_000_000u64;
    let mut base: u128 = 1_000_000_000_000; // 1,000,000 tokens (6 dp)
    let mut quote_r: u128 = 100_000_000_000; // 100 SOL
    let fee = 100u32; // fixture-pumpfun 1%
    let mut events = vec![];
    let mut seq = 0u64;
    let mut push = |t: u64, payload: EventPayload, events: &mut Vec<MarketEvent>| {
        events.push(MarketEvent {
            schema_version: 1,
            seq,
            source_id: 0,
            venue: 0,
            inst: 0,
            source_time_ms: Some(t),
            receipt_time_ms: t,
            slot: 0,
            signature: format!("s{seq}"),
            ix_index: 0,
            commitment: Commitment::Confirmed,
            ordering: OrderingQuality::Total,
            payload,
        });
        seq += 1;
    };
    push(
        start,
        EventPayload::InstrumentDiscovered {
            base_reserve: base,
            quote_reserve: quote_r,
        },
        &mut events,
    );
    let mut buy =
        |t: u64, sol: u128, base: &mut u128, quote_r: &mut u128, events: &mut Vec<MarketEvent>| {
            let (out, _) = cp_out(*quote_r, *base, sol, fee);
            *quote_r += sol;
            *base -= out;
            push(
                t,
                EventPayload::Swap {
                    side: Side::Buy,
                    trader: t,
                    base_amount: out,
                    quote_amount: sol,
                    base_reserve_after: *base,
                    quote_reserve_after: *quote_r,
                },
                events,
            );
        };
    for t in [1_000, 2_000, 3_000] {
        buy(start + t, 100_000_000, &mut base, &mut quote_r, &mut events);
    }
    // signal at 11s: window (1s, 11s] holds swaps at 2s, 3s, 11s → 3 swaps
    buy(
        start + 11_000,
        100_000_000,
        &mut base,
        &mut quote_r,
        &mut events,
    );
    let signal_reserves = (base, quote_r);
    // price moves before the order arrives at 11.5 s: fill must use these reserves
    buy(
        start + 11_200,
        2_000_000_000,
        &mut base,
        &mut quote_r,
        &mut events,
    );
    let arrival_reserves = (base, quote_r);
    buy(
        start + 12_000,
        100_000_000,
        &mut base,
        &mut quote_r,
        &mut events,
    );
    // big buy lifts the price > 5% → take profit; exit arrives at 20.5 s
    buy(
        start + 20_000,
        20_000_000_000,
        &mut base,
        &mut quote_r,
        &mut events,
    );
    let exit_reserves = (base, quote_r);
    buy(
        start + 21_000,
        100_000_000,
        &mut base,
        &mut quote_r,
        &mut events,
    );

    let mut venues = venue_registry();
    venues.truncate(1);
    let ds = Arc::new(Dataset {
        manifest: DatasetManifest {
            id: "hand".into(),
            version: "1".into(),
            hash: "sha256:hand".into(),
            seed: 0,
            generator_version: "hand".into(),
            rng_version: "-".into(),
            synthetic: true,
            label: "Synthetic test fixture".into(),
            source: "test".into(),
            interval_start_ms: start,
            interval_end_ms: start + 60_000,
            event_schema_version: 1,
            event_count: events.len(),
            instrument_count: 1,
            ordering_quality: "total".into(),
            missing_intervals: vec![],
            universe_rule: "-".into(),
            includes_failed_instruments: true,
            license: "-".into(),
            notes: vec![],
        },
        venues,
        instruments: vec![InstrumentMeta {
            id: "TOK".into(),
            pool_id: "POOL".into(),
            symbol: "TOK".into(),
            name: "Token".into(),
            venue: 0,
            base_decimals: 6,
            quote_asset: "SOL".into(),
            created_ms: start,
            safety: "unknown".into(),
        }],
        events,
    });
    let c = compiled(json!({
        "schemaVersion": 1, "name": "hand",
        "universe": {"venues": ["fixture-pumpfun"], "quoteAssets": ["SOL"]},
        "entry": {"op": "gte", "left": {"feature": "swap_count", "windowMs": 10000}, "right": {"type": "count", "value": 3}},
        "sizing": {"kind": "fixed_quote", "amountAtomic": "1000000000"},
        "exits": {"takeProfitBps": 500},
        "limits": {"maxOpenPositions": 1, "maxOrderQuoteAtomic": "1000000000", "maxSlippageBps": 5000, "maxDataAgeMs": 5000, "cooldownMs": 60000},
        "costProfileId": "fixture-cost-v1"
    }));
    let cfg = RunConfig {
        warmup_ms: 0,
        latency_override_ms: Some(500),
        failure_override_ppm: Some(0),
        ..Default::default()
    };
    let r = run_backtest(ds, c, cfg, None, None).unwrap();
    assert_eq!(
        r.orders.len(),
        2,
        "one entry and one exit: {:#?}",
        r.traces.iter().map(|t| &t.summary).collect::<Vec<_>>()
    );
    let nf: u128 = 5_000 + 100_000;
    // entry: quote uses signal reserves, fill uses arrival reserves
    let (q_expected, _) = cp_out(signal_reserves.1, signal_reserves.0, 1_000_000_000, fee);
    assert_eq!(r.orders[0].quote.expected_out, q_expected);
    let (tokens, buy_fee) = cp_out(arrival_reserves.1, arrival_reserves.0, 1_000_000_000, fee);
    match r.orders[0].outcome.as_ref().unwrap() {
        FillOutcome::Filled {
            amount_out,
            venue_fee,
            ..
        } => {
            assert_eq!(*amount_out, tokens);
            assert_eq!(*venue_fee, buy_fee);
            assert!(
                tokens < q_expected,
                "price moved up between signal and arrival"
            );
        }
        o => panic!("entry not filled: {o:?}"),
    }
    let (proceeds, _) = cp_out(exit_reserves.0, exit_reserves.1, tokens, fee);
    let t = &r.trades[0];
    assert_eq!(t.exit_reason, "take_profit");
    assert_eq!(t.proceeds_atomic, proceeds);
    assert_eq!(t.cost_atomic, 1_000_000_000 + nf);
    assert_eq!(
        t.pnl_atomic,
        proceeds as i128 - nf as i128 - (1_000_000_000 + nf) as i128
    );
    let cash = r
        .ledger_balances
        .iter()
        .find(|b| b.account == "cash" && b.asset == "SOL")
        .unwrap()
        .amount;
    assert_eq!(
        cash,
        10_000_000_000 - 1_000_000_000 - nf as i128 + proceeds as i128 - nf as i128
    );
    assert_eq!(r.metrics.closed_trades, 1);
    assert_eq!(r.metrics.network_fees_atomic, 2 * nf);
}

#[test]
fn zero_trade_run_reports_no_fabricated_metrics() {
    let ds = small_ds();
    let c = compiled(json!({
        "schemaVersion": 1, "name": "never",
        "universe": {"venues": ["fixture-pumpfun"], "quoteAssets": ["SOL"]},
        "entry": {"op": "gte", "left": {"feature": "swap_count", "windowMs": 60000}, "right": {"type": "count", "value": 1000000}},
        "sizing": {"kind": "fixed_quote", "amountAtomic": "1000000000"},
        "exits": {"stopLossBps": 500},
        "limits": {"maxOpenPositions": 1, "maxOrderQuoteAtomic": "1000000000", "maxSlippageBps": 300, "maxDataAgeMs": 5000, "cooldownMs": 0},
        "costProfileId": "fixture-cost-v1"
    }));
    let r = run_backtest(ds, c, RunConfig::default(), None, None).unwrap();
    assert_eq!(r.metrics.closed_trades, 0);
    assert_eq!(r.metrics.win_rate, None);
    assert_eq!(r.metrics.profit_factor, None);
    assert_eq!(r.metrics.net_pnl_atomic, 0);
    let s = serde_json::to_string(&r).unwrap();
    assert!(!s.contains("NaN") && !s.contains("inf"));
}

#[test]
fn optimization_never_touches_holdout_during_selection() {
    let ds = small_ds();
    let t = templates::template("active-liquid-momentum").unwrap();
    let req = crate::optimize::ExperimentRequest {
        base: t.doc.clone(),
        params: vec![crate::optimize::ParamRange {
            path: "/exits/stopLossBps".into(),
            values: vec![json!(500), json!(1200)],
        }],
        objective: "return_over_drawdown".into(),
        run: None,
        train_bps: 5000,
        validation_bps: 2500,
    };
    let r = crate::optimize::run_experiment(ds.clone(), &req).unwrap();
    assert_eq!(r.candidates.len(), 3);
    let with_holdout = r.candidates.iter().filter(|c| c.holdout.is_some()).count();
    assert!(with_holdout <= 2 && r.holdout_evaluations as usize == with_holdout);
    assert!(r
        .candidates
        .iter()
        .filter(|c| c.holdout.is_some())
        .all(|c| c.is_baseline || c.id == r.selected_id));
    let bad = crate::optimize::ExperimentRequest {
        params: vec![crate::optimize::ParamRange {
            path: "/limits/maxOrderQuoteAtomic".into(),
            values: vec![json!("1")],
        }],
        ..req
    };
    assert!(crate::optimize::run_experiment(ds, &bad).is_err());
}

#[test]
fn eng04_duplicates_and_late_events_are_dropped_deterministically() {
    let ds = Arc::new(generate(&FixtureConfig::default()));
    let c = compile(
        &templates::template("active-liquid-momentum").unwrap().doc,
        &CompileContext::default(),
    )
    .unwrap();
    let clean = run_backtest(ds.clone(), c.clone(), RunConfig::default(), None, None).unwrap();
    // Corrupt the stream: duplicate every 7th event, and insert a stale copy
    // of an earlier event (late arrival) every 11th event.
    let mut evs = Vec::with_capacity(ds.events.len() * 2);
    for (i, ev) in ds.events.iter().enumerate() {
        evs.push(ev.clone());
        if i % 7 == 0 {
            evs.push(ev.clone());
        }
        if i % 11 == 0 && i > 100 {
            let mut late = ds.events[i - 50].clone();
            late.seq = ev.seq + 1_000_000_000; // new sequence, old receipt time
            if late.receipt_time_ms < ev.receipt_time_ms {
                evs.push(late);
            }
        }
    }
    let mut eng = Engine::new(ds.clone(), c, RunConfig::default()).unwrap();
    for ev in &evs {
        if !eng.step(ev) {
            break;
        }
    }
    let dirty = eng.result(true, false, 0);
    assert!(dirty.counters.duplicates_dropped > 0);
    assert!(dirty.counters.late_dropped > 0);
    assert_eq!(clean.counters.duplicates_dropped, 0);
    assert_eq!(clean.counters.late_dropped, 0);
    assert_eq!(
        clean.hashes.decisions, dirty.hashes.decisions,
        "decisions must not change"
    );
    assert_eq!(
        clean.hashes.ledger, dirty.hashes.ledger,
        "ledger must not change"
    );
}
