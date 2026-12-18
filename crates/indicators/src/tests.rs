use super::indicator::IndState;
use super::*;
use studio_strategy::FeatureKey as K;

fn feed(k: K, closes: &[(f64, f64, f64)]) -> Vec<Option<f64>> {
    let mut s = IndState::new(&k);
    closes
        .iter()
        .map(|(h, l, c)| s.on_close(*h, *l, *c))
        .collect()
}

fn c(xs: &[f64]) -> Vec<(f64, f64, f64)> {
    xs.iter().map(|x| (*x, *x, *x)).collect()
}

#[test]
fn reference_indicator_values() {
    let sma = feed(
        K::Sma {
            interval_ms: 60_000,
            period: 3,
        },
        &c(&[1.0, 2.0, 3.0, 4.0, 5.0]),
    );
    assert_eq!(sma, vec![None, None, Some(2.0), Some(3.0), Some(4.0)]);

    let ema = feed(
        K::Ema {
            interval_ms: 60_000,
            period: 3,
        },
        &c(&[1.0, 2.0, 3.0, 4.0, 5.0]),
    );
    assert_eq!(ema, vec![None, None, Some(2.0), Some(3.0), Some(4.0)]);

    let rsi = feed(
        K::Rsi {
            interval_ms: 60_000,
            period: 2,
        },
        &c(&[1.0, 2.0, 1.0, 2.0]),
    );
    assert_eq!(rsi, vec![None, None, Some(50.0), Some(75.0)]);

    let up = feed(
        K::BollingerUpper {
            interval_ms: 60_000,
            period: 2,
            std_dev_x100: 200,
        },
        &c(&[1.0, 3.0]),
    );
    let lo = feed(
        K::BollingerLower {
            interval_ms: 60_000,
            period: 2,
            std_dev_x100: 200,
        },
        &c(&[1.0, 3.0]),
    );
    assert_eq!(up[1], Some(4.0));
    assert_eq!(lo[1], Some(0.0));

    let atr = feed(
        K::Atr {
            interval_ms: 60_000,
            period: 2,
        },
        &[(2.0, 1.0, 1.5), (3.0, 1.0, 2.0), (2.0, 1.5, 1.8)],
    );
    assert_eq!(atr, vec![None, None, Some(1.25)]);

    let macd = feed(
        K::Macd {
            interval_ms: 60_000,
            fast: 2,
            slow: 3,
        },
        &c(&[1.0, 2.0, 3.0, 4.0]),
    );
    // fast EMA(2): seed 1.5 → 2.5 → 3.5; slow EMA(3): seed 2 → 3
    assert_eq!(macd, vec![None, None, Some(0.5), Some(0.5)]);
}

fn meta() -> Vec<InstrumentMeta> {
    vec![InstrumentMeta {
        id: "A".into(),
        pool_id: "P".into(),
        symbol: "A".into(),
        name: "A".into(),
        venue: 0,
        base_decimals: 6,
        quote_asset: "SOL".into(),
        created_ms: 0,
        safety: "unknown".into(),
    }]
}

fn ev(seq: u64, t: u64, payload: EventPayload) -> MarketEvent {
    MarketEvent {
        schema_version: 1,
        seq,
        source_id: 0,
        venue: 0,
        inst: if matches!(payload, EventPayload::FeedHealth { .. }) {
            NO_INSTRUMENT
        } else {
            0
        },
        source_time_ms: Some(t),
        receipt_time_ms: t,
        slot: 0,
        signature: String::new(),
        ix_index: 0,
        commitment: Commitment::Confirmed,
        ordering: OrderingQuality::Total,
        payload,
    }
}

fn swap(seq: u64, t: u64, quote_res: u128, trader: u64) -> MarketEvent {
    ev(
        seq,
        t,
        EventPayload::Swap {
            side: Side::Buy,
            trader,
            base_amount: 1,
            quote_amount: 1_000,
            base_reserve_after: 1_000_000,
            quote_reserve_after: quote_res,
        },
    )
}

#[test]
fn rolling_window_warmup_and_idle_expiry() {
    let keys = [
        K::SwapCount { window_ms: 10_000 },
        K::UniqueTraders { window_ms: 10_000 },
        K::VolumeQuote { window_ms: 10_000 },
    ];
    let mut fs = FeatureStore::new(&keys, &meta());
    fs.on_event(&ev(
        0,
        1_000,
        EventPayload::InstrumentDiscovered {
            base_reserve: 1_000_000,
            quote_reserve: 1_000_000_000,
        },
    ));
    fs.on_event(&swap(1, 2_000, 1_000_000_000, 7));
    fs.on_event(&swap(2, 5_000, 1_000_000_000, 7));
    fs.on_event(&swap(3, 9_000, 1_000_000_000, 8));
    // warm-up: first seen at 1s, so a full 10s window exists only from 11s
    assert_eq!(fs.value(0, 0, 9_000), None);
    assert_eq!(fs.value(0, 0, 11_000), Some(Value::Num(3.0)));
    assert_eq!(fs.value(0, 1, 11_000), Some(Value::Num(2.0)));
    assert_eq!(fs.value(0, 2, 11_000), Some(Value::Atomic(3_000)));
    // window (now-10s, now]: at 12s the swap at 2s has expired (boundary exclusive)
    assert_eq!(fs.value(0, 0, 12_000), Some(Value::Num(2.0)));
    // idle period: no events, values still expire by event time
    assert_eq!(fs.value(0, 0, 30_000), Some(Value::Num(0.0)));
    assert_eq!(fs.value(0, 1, 30_000), Some(Value::Num(0.0)));
}

#[test]
fn feed_gap_makes_overlapping_windows_unknown() {
    let keys = [K::SwapCount { window_ms: 10_000 }];
    let mut fs = FeatureStore::new(&keys, &meta());
    fs.on_event(&ev(
        0,
        0,
        EventPayload::InstrumentDiscovered {
            base_reserve: 1_000_000,
            quote_reserve: 1_000_000_000,
        },
    ));
    fs.on_event(&ev(
        1,
        20_000,
        EventPayload::FeedHealth {
            status: FeedStatus::Gap,
            detail: String::new(),
        },
    ));
    assert_eq!(fs.value(0, 0, 21_000), None);
    fs.on_event(&ev(
        2,
        25_000,
        EventPayload::FeedHealth {
            status: FeedStatus::Healthy,
            detail: String::new(),
        },
    ));
    assert_eq!(
        fs.value(0, 0, 30_000),
        None,
        "window still overlaps the gap"
    );
    assert_eq!(fs.value(0, 0, 35_001), Some(Value::Num(0.0)));
}

#[test]
fn candle_indicator_has_no_lookahead() {
    let keys = [K::Sma {
        interval_ms: 60_000,
        period: 2,
    }];
    let mut fs = FeatureStore::new(&keys, &meta());
    // price = quote/1e9 / (base/1e6); base 1e6 → price = quote/1e9
    fs.on_event(&swap(0, 0, 1_000_000_000, 1)); // price 1 in candle [0,60s)
    fs.on_event(&swap(1, 61_000, 3_000_000_000, 1)); // closes candle 0 (close 1), opens [60,120)
    assert_eq!(fs.value(0, 0, 61_000), None, "only one closed candle");
    // candle [60,120) closes at 120s with close 3: not visible at 119.999s
    assert_eq!(fs.value(0, 0, 119_999), None);
    assert_eq!(fs.value(0, 0, 120_000), Some(Value::Num(2.0)));
}
