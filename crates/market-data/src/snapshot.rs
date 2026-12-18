//! Read-side market summaries for the explorer (not on the trading path).

use crate::Dataset;
use serde::Serialize;
use studio_domain::*;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketRow {
    pub id: String,
    pub pool_id: String,
    pub symbol: String,
    pub name: String,
    pub venue: String,
    pub created_ms: u64,
    pub age_ms: u64,
    pub price: Option<f64>,
    #[serde(with = "studio_domain::atomic::as_str")]
    pub liquidity_quote_atomic: u128,
    #[serde(with = "studio_domain::atomic::as_str")]
    pub volume_5m_atomic: u128,
    #[serde(with = "studio_domain::atomic::as_str")]
    pub volume_1h_atomic: u128,
    pub swaps_5m: u32,
    pub swaps_1h: u32,
    pub return_5m_bps: Option<f64>,
    pub return_1h_bps: Option<f64>,
    pub last_event_ms: u64,
    pub data_age_ms: u64,
    pub freshness: String,
    pub safety: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candle {
    pub t: u64,
    pub o: f64,
    pub h: f64,
    pub l: f64,
    pub c: f64,
    #[serde(with = "studio_domain::atomic::as_str")]
    pub volume_atomic: u128,
    pub swaps: u32,
}

fn reserves(p: &EventPayload) -> Option<(u128, u128)> {
    match p {
        EventPayload::InstrumentDiscovered {
            base_reserve,
            quote_reserve,
        } => Some((*base_reserve, *quote_reserve)),
        EventPayload::Swap {
            base_reserve_after,
            quote_reserve_after,
            ..
        } => Some((*base_reserve_after, *quote_reserve_after)),
        EventPayload::LiquidityChange {
            base_reserve_after,
            quote_reserve_after,
            ..
        } => Some((*base_reserve_after, *quote_reserve_after)),
        EventPayload::FeedHealth { .. } => None,
    }
}

/// Summaries of every instrument as observed at `at_ms` (receipt clock).
pub fn market_snapshot(ds: &Dataset, at_ms: u64) -> Vec<MarketRow> {
    struct Acc {
        last: Option<(u128, u128)>,
        last_ms: u64,
        p5: Option<f64>,
        p60: Option<f64>,
        v5: u128,
        v60: u128,
        s5: u32,
        s60: u32,
    }
    let mut acc: Vec<Acc> = ds
        .instruments
        .iter()
        .map(|_| Acc {
            last: None,
            last_ms: 0,
            p5: None,
            p60: None,
            v5: 0,
            v60: 0,
            s5: 0,
            s60: 0,
        })
        .collect();
    for e in ds.events.iter().take_while(|e| e.receipt_time_ms <= at_ms) {
        if e.inst == NO_INSTRUMENT {
            continue;
        }
        let a = &mut acc[e.inst as usize];
        let dec = ds.instruments[e.inst as usize].base_decimals;
        if let Some((b, q)) = reserves(&e.payload) {
            let t = e.receipt_time_ms;
            let price = spot_price(b, q, dec);
            if t <= at_ms.saturating_sub(300_000) {
                a.p5 = price;
            }
            if t <= at_ms.saturating_sub(3_600_000) {
                a.p60 = price;
            }
            a.last = Some((b, q));
            a.last_ms = t;
            if let EventPayload::Swap { quote_amount, .. } = e.payload {
                if t > at_ms.saturating_sub(300_000) {
                    a.v5 += quote_amount;
                    a.s5 += 1;
                }
                if t > at_ms.saturating_sub(3_600_000) {
                    a.v60 += quote_amount;
                    a.s60 += 1;
                }
            }
        }
    }
    ds.instruments
        .iter()
        .zip(acc)
        .filter(|(m, a)| a.last.is_some() && m.created_ms <= at_ms)
        .map(|(m, a)| {
            let (b, q) = a.last.unwrap();
            let price = spot_price(b, q, m.base_decimals);
            let ret = |old: Option<f64>| match (old, price) {
                (Some(o), Some(p)) if o > 0.0 => Some((p / o - 1.0) * 10_000.0),
                _ => None,
            };
            let data_age = at_ms.saturating_sub(a.last_ms);
            MarketRow {
                id: m.id.clone(),
                pool_id: m.pool_id.clone(),
                symbol: m.symbol.clone(),
                name: m.name.clone(),
                venue: ds.venues[m.venue as usize].id.clone(),
                created_ms: m.created_ms,
                age_ms: at_ms.saturating_sub(m.created_ms),
                price,
                liquidity_quote_atomic: q,
                volume_5m_atomic: a.v5,
                volume_1h_atomic: a.v60,
                swaps_5m: a.s5,
                swaps_1h: a.s60,
                return_5m_bps: ret(a.p5),
                return_1h_bps: ret(a.p60),
                last_event_ms: a.last_ms,
                data_age_ms: data_age,
                freshness: if data_age <= 60_000 {
                    "fresh".into()
                } else if data_age <= 900_000 {
                    "quiet".into()
                } else {
                    "stale".into()
                },
                safety: m.safety.clone(),
            }
        })
        .collect()
}

/// OHLC candles from pool spot prices for charts (flat candles fill gaps).
pub fn candles(ds: &Dataset, inst: u32, interval_ms: u64, until_ms: u64) -> Vec<Candle> {
    let dec = ds.instruments[inst as usize].base_decimals;
    let mut out: Vec<Candle> = Vec::new();
    for e in ds
        .events
        .iter()
        .take_while(|e| e.receipt_time_ms <= until_ms)
    {
        if e.inst != inst {
            continue;
        }
        let Some((b, q)) = reserves(&e.payload) else {
            continue;
        };
        let Some(p) = spot_price(b, q, dec) else {
            continue;
        };
        let bucket = e.receipt_time_ms / interval_ms * interval_ms;
        if let Some(last) = out.last() {
            let mut t = last.t + interval_ms;
            let c = last.c;
            while t < bucket && out.len() < 5000 {
                out.push(Candle {
                    t,
                    o: c,
                    h: c,
                    l: c,
                    c,
                    volume_atomic: 0,
                    swaps: 0,
                });
                t += interval_ms;
            }
        }
        match out.last_mut() {
            Some(c) if c.t == bucket => {
                c.h = c.h.max(p);
                c.l = c.l.min(p);
                c.c = p;
            }
            _ => out.push(Candle {
                t: bucket,
                o: p,
                h: p,
                l: p,
                c: p,
                volume_atomic: 0,
                swaps: 0,
            }),
        }
        if let EventPayload::Swap { quote_amount, .. } = e.payload {
            let c = out.last_mut().unwrap();
            c.volume_atomic += quote_amount;
            c.swaps += 1;
        }
    }
    out
}
