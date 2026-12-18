//! Incremental, event-time feature state shared by every strategy. Each
//! distinct feature is maintained once per instrument; rolling windows
//! expire by event time (including idle periods); candle indicators update
//! only when a candle interval has fully closed. Windows that overlap a
//! known feed gap report Unknown rather than an undercounted value.

mod indicator;

use indicator::IndState;
use std::collections::{HashMap, VecDeque};
use studio_domain::*;
use studio_strategy::{FeatureKey, Value};

#[derive(Clone, Copy, Debug)]
struct SwapRec {
    t: u64,
    quote: u128,
    buy: bool,
    trader: u64,
}

#[derive(Clone, Debug)]
struct WindowAgg {
    w: u64,
    recs: VecDeque<SwapRec>,
    count: u32,
    vol: u128,
    buys: u32,
    sells: u32,
    buy_vol: u128,
    sell_vol: u128,
    traders: Option<HashMap<u64, u32>>,
}

impl WindowAgg {
    fn new(w: u64, track_traders: bool) -> Self {
        WindowAgg {
            w,
            recs: VecDeque::new(),
            count: 0,
            vol: 0,
            buys: 0,
            sells: 0,
            buy_vol: 0,
            sell_vol: 0,
            traders: track_traders.then(HashMap::new),
        }
    }
    fn push(&mut self, r: SwapRec) {
        self.count += 1;
        self.vol += r.quote;
        if r.buy {
            self.buys += 1;
            self.buy_vol += r.quote;
        } else {
            self.sells += 1;
            self.sell_vol += r.quote;
        }
        if let Some(t) = &mut self.traders {
            *t.entry(r.trader).or_insert(0) += 1;
        }
        self.recs.push_back(r);
    }
    /// Window is (now - w, now].
    fn evict(&mut self, now: u64) {
        let cutoff = now.saturating_sub(self.w);
        while let Some(r) = self.recs.front() {
            if r.t > cutoff {
                break;
            }
            let r = self.recs.pop_front().unwrap();
            self.count -= 1;
            self.vol -= r.quote;
            if r.buy {
                self.buys -= 1;
                self.buy_vol -= r.quote;
            } else {
                self.sells -= 1;
                self.sell_vol -= r.quote;
            }
            if let Some(t) = &mut self.traders {
                if let Some(c) = t.get_mut(&r.trader) {
                    *c -= 1;
                    if *c == 0 {
                        t.remove(&r.trader);
                    }
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
struct CandleSeries {
    interval: u64,
    start: Option<u64>,
    o: f64,
    h: f64,
    l: f64,
    c: f64,
    /// (global feature index, state)
    inds: Vec<(u16, IndState)>,
}

impl CandleSeries {
    fn close_current(&mut self, values: &mut [Option<Value>]) {
        for (k, st) in &mut self.inds {
            values[*k as usize] = st.on_close(self.h, self.l, self.c).map(Value::Num);
        }
    }

    /// Close every candle that ended at or before `now`, filling idle
    /// intervals with flat candles (bounded).
    fn advance(&mut self, now: u64, values: &mut [Option<Value>]) {
        let Some(mut start) = self.start else { return };
        let mut filled = 0;
        while start + self.interval <= now {
            self.close_current(values);
            start += self.interval;
            self.o = self.c;
            self.h = self.c;
            self.l = self.c;
            filled += 1;
            if filled > 600 {
                // very long idle period: jump ahead without further closes
                start = now / self.interval * self.interval;
                break;
            }
        }
        self.start = Some(start);
    }

    fn on_price(&mut self, t: u64, p: f64, values: &mut [Option<Value>]) {
        let bucket = t / self.interval * self.interval;
        match self.start {
            None => {
                self.start = Some(bucket);
                self.o = p;
                self.h = p;
                self.l = p;
                self.c = p;
            }
            Some(_) => {
                self.advance(t, values);
                self.h = self.h.max(p);
                self.l = self.l.min(p);
                self.c = p;
            }
        }
    }
}

#[derive(Clone, Debug)]
struct InstFeatures {
    first_seen: Option<u64>,
    last_event: Option<u64>,
    base: u128,
    quote: u128,
    price: Option<f64>,
    windows: Vec<WindowAgg>,
    prices: VecDeque<(u64, f64)>,
    candles: Vec<CandleSeries>,
    /// Cached candle-indicator values by global feature index.
    ind_values: Vec<Option<Value>>,
}

pub struct FeatureStore {
    keys: Vec<FeatureKey>,
    index: HashMap<FeatureKey, u16>,
    window_ms: Vec<u64>,
    max_return_w: u64,
    insts: Vec<InstFeatures>,
    decimals: Vec<u32>,
    created: Vec<u64>,
    venue_of: Vec<u16>,
    /// Known feed gaps per venue: (start, end).
    gaps: Vec<(u16, u64, u64)>,
    open_gap: HashMap<u16, u64>,
    pub events_processed: u64,
}

impl FeatureStore {
    pub fn new(keys: &[FeatureKey], instruments: &[InstrumentMeta]) -> Self {
        let mut uniq: Vec<FeatureKey> = Vec::new();
        for k in keys {
            if !uniq.contains(k) {
                uniq.push(*k);
            }
        }
        let index: HashMap<FeatureKey, u16> = uniq
            .iter()
            .enumerate()
            .map(|(i, k)| (*k, i as u16))
            .collect();
        let mut window_ms: Vec<u64> = uniq
            .iter()
            .filter(|k| !matches!(k, FeatureKey::Return { .. }))
            .filter_map(|k| k.window_ms())
            .collect();
        window_ms.sort();
        window_ms.dedup();
        let track_traders = uniq
            .iter()
            .any(|k| matches!(k, FeatureKey::UniqueTraders { .. }));
        let max_return_w = uniq
            .iter()
            .filter_map(|k| {
                if let FeatureKey::Return { window_ms } = k {
                    Some(*window_ms)
                } else {
                    None
                }
            })
            .max()
            .unwrap_or(0);
        let mut intervals: Vec<u64> = uniq.iter().filter_map(|k| k.interval_ms()).collect();
        intervals.sort();
        intervals.dedup();
        let make_candles = || {
            intervals
                .iter()
                .map(|iv| CandleSeries {
                    interval: *iv,
                    start: None,
                    o: 0.0,
                    h: 0.0,
                    l: 0.0,
                    c: 0.0,
                    inds: uniq
                        .iter()
                        .enumerate()
                        .filter(|(_, k)| k.interval_ms() == Some(*iv))
                        .map(|(i, k)| (i as u16, IndState::new(k)))
                        .collect(),
                })
                .collect::<Vec<_>>()
        };
        let insts = instruments
            .iter()
            .map(|_| InstFeatures {
                first_seen: None,
                last_event: None,
                base: 0,
                quote: 0,
                price: None,
                windows: window_ms
                    .iter()
                    .map(|w| WindowAgg::new(*w, track_traders))
                    .collect(),
                prices: VecDeque::new(),
                candles: make_candles(),
                ind_values: vec![None; uniq.len()],
            })
            .collect();
        FeatureStore {
            keys: uniq,
            index,
            window_ms,
            max_return_w,
            insts,
            decimals: instruments.iter().map(|m| m.base_decimals).collect(),
            created: instruments.iter().map(|m| m.created_ms).collect(),
            venue_of: instruments.iter().map(|m| m.venue).collect(),
            gaps: Vec::new(),
            open_gap: HashMap::new(),
            events_processed: 0,
        }
    }

    pub fn keys(&self) -> &[FeatureKey] {
        &self.keys
    }

    pub fn index_of(&self, k: &FeatureKey) -> Option<u16> {
        self.index.get(k).copied()
    }

    pub fn reserves(&self, inst: u32) -> (u128, u128) {
        let f = &self.insts[inst as usize];
        (f.base, f.quote)
    }

    pub fn price(&self, inst: u32) -> Option<f64> {
        self.insts[inst as usize].price
    }

    pub fn last_event_ms(&self, inst: u32) -> Option<u64> {
        self.insts[inst as usize].last_event
    }

    pub fn venue_in_gap(&self, venue: u16) -> bool {
        self.open_gap.contains_key(&venue)
    }

    pub fn on_event(&mut self, ev: &MarketEvent) {
        self.events_processed += 1;
        let t = ev.receipt_time_ms;
        if let EventPayload::FeedHealth { status, .. } = &ev.payload {
            match status {
                FeedStatus::Gap | FeedStatus::Degraded => {
                    self.open_gap.entry(ev.venue).or_insert(t);
                }
                FeedStatus::Healthy => {
                    if let Some(s) = self.open_gap.remove(&ev.venue) {
                        self.gaps.push((ev.venue, s, t));
                    }
                }
            }
            return;
        }
        if ev.inst == NO_INSTRUMENT {
            return;
        }
        let dec = self.decimals[ev.inst as usize];
        let f = &mut self.insts[ev.inst as usize];
        if f.first_seen.is_none() {
            f.first_seen = Some(t);
        }
        f.last_event = Some(t);
        let (b, q) = match &ev.payload {
            EventPayload::InstrumentDiscovered {
                base_reserve,
                quote_reserve,
            } => (*base_reserve, *quote_reserve),
            EventPayload::Swap {
                base_reserve_after,
                quote_reserve_after,
                side,
                trader,
                quote_amount,
                ..
            } => {
                let rec = SwapRec {
                    t,
                    quote: *quote_amount,
                    buy: *side == Side::Buy,
                    trader: *trader,
                };
                for w in &mut f.windows {
                    w.push(rec);
                }
                (*base_reserve_after, *quote_reserve_after)
            }
            EventPayload::LiquidityChange {
                base_reserve_after,
                quote_reserve_after,
                ..
            } => (*base_reserve_after, *quote_reserve_after),
            EventPayload::FeedHealth { .. } => unreachable!(),
        };
        f.base = b;
        f.quote = q;
        f.price = spot_price(b, q, dec);
        if let Some(p) = f.price {
            if self.max_return_w > 0 {
                f.prices.push_back((t, p));
                // keep one sample at or before the oldest window start
                let cutoff = t.saturating_sub(self.max_return_w);
                while f.prices.len() >= 2 && f.prices[1].0 <= cutoff {
                    f.prices.pop_front();
                }
            }
            for c in &mut f.candles {
                c.on_price(t, p, &mut f.ind_values);
            }
        }
    }

    fn gap_overlaps(&self, venue: u16, from: u64, to: u64) -> bool {
        if let Some(s) = self.open_gap.get(&venue) {
            if *s <= to {
                return true;
            }
        }
        self.gaps
            .iter()
            .any(|(v, s, e)| *v == venue && *s < to && *e > from)
    }

    /// Current value of a feature for an instrument at observation time `now`.
    pub fn value(&mut self, inst: u32, key_idx: u16, now: u64) -> Option<Value> {
        let key = self.keys[key_idx as usize];
        let venue = self.venue_of[inst as usize];
        let created = self.created[inst as usize];
        let w_needed = key.window_ms();
        if let Some(w) = w_needed {
            let first = self.insts[inst as usize].first_seen?;
            if first + w > now {
                return None; // warm-up: a full window has not been observed
            }
            if self.gap_overlaps(venue, now.saturating_sub(w), now) {
                return None; // incomplete data inside the window
            }
        }
        let f = &mut self.insts[inst as usize];
        match key {
            FeatureKey::Price => f.price.map(Value::Num),
            FeatureKey::LiquidityQuote => f.first_seen.map(|_| Value::Atomic(f.quote)),
            FeatureKey::MarketAge => f
                .first_seen
                .map(|_| Value::Num(now.saturating_sub(created) as f64)),
            FeatureKey::DataAge => f
                .last_event
                .map(|t| Value::Num(now.saturating_sub(t) as f64)),
            FeatureKey::Return { window_ms } => {
                let then = now.saturating_sub(window_ms);
                let old = f
                    .prices
                    .iter()
                    .rev()
                    .find(|(t, _)| *t <= then)
                    .map(|(_, p)| *p)?;
                let p = f.price?;
                if old <= 0.0 {
                    return None;
                }
                Some(Value::Num((p / old - 1.0) * 10_000.0))
            }
            k if k.window_ms().is_some() => {
                let wi = self
                    .window_ms
                    .iter()
                    .position(|w| Some(*w) == k.window_ms())?;
                let w = &mut f.windows[wi];
                w.evict(now);
                Some(match k {
                    FeatureKey::SwapCount { .. } => Value::Num(w.count as f64),
                    FeatureKey::VolumeQuote { .. } => Value::Atomic(w.vol),
                    FeatureKey::BuyCount { .. } => Value::Num(w.buys as f64),
                    FeatureKey::SellCount { .. } => Value::Num(w.sells as f64),
                    FeatureKey::BuyVolumeQuote { .. } => Value::Atomic(w.buy_vol),
                    FeatureKey::SellVolumeQuote { .. } => Value::Atomic(w.sell_vol),
                    FeatureKey::UniqueTraders { .. } => {
                        Value::Num(w.traders.as_ref().map(|t| t.len()).unwrap_or(0) as f64)
                    }
                    _ => unreachable!(),
                })
            }
            _ => {
                // candle indicator: close any candles that ended before now
                for c in &mut f.candles {
                    c.advance(now, &mut f.ind_values);
                }
                f.ind_values[key_idx as usize]
            }
        }
    }

    /// Fill `out` with values for the given global feature indices.
    pub fn fill(&mut self, inst: u32, idxs: &[u16], now: u64, out: &mut Vec<Option<Value>>) {
        out.clear();
        for k in idxs {
            let v = self.value(inst, *k, now);
            out.push(v);
        }
    }
}

#[cfg(test)]
mod tests;
