//! Live market data normalization for the GeckoTerminal public API.
//!
//! This module contains **no network code**: it turns already-fetched
//! GeckoTerminal JSON documents into the engine's canonical `MarketEvent`s.
//! The HTTP client lives in `studio-adapters`. Keeping the parsing pure lets
//! the contract tests run offline against recorded responses in
//! `fixtures/live/`.
//!
//! What the source does and does not establish (see docs/DATA_CONTRACT.md):
//! - Trades are real on-chain swaps observed by GeckoTerminal, with block
//!   number, transaction signature, second-precision block time, direction
//!   and token amounts. Commitment level is not stated (`Commitment::Unknown`)
//!   and intra-block order is not established (`OrderingQuality::SlotOnly`).
//! - Pool reserves are **not** provided. The engine needs reserves for its
//!   constant-product fill model, so we estimate them from the USD liquidity
//!   figure and the spot price, then keep `k` constant across trades. Every
//!   fill built on that is a price-based approximation, and is labelled so.
//! - Token safety is never asserted: it is always `Unknown`.

use crate::{Dataset, DatasetManifest, MarketRow};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashSet, VecDeque};
use studio_domain::*;

pub const SOURCE_ID: &str = "geckoterminal";
/// Numeric source id carried on events (the synthetic fixture uses 1).
pub const SOURCE_NUM: u16 = 2;
pub const ATTRIBUTION: &str = "Market data: GeckoTerminal";
pub const SOURCE_LABEL: &str = "GeckoTerminal public API · real Solana trades · simulated fills";
pub const WSOL_MINT: &str = "So11111111111111111111111111111111111111112";
/// The trades endpoint returns at most this many trades per pool.
pub const TRADES_PAGE: usize = 300;
const SEEN_CAP: usize = 4_000;

/// Live venue families. `supported: false`: data only, no execution adapter.
pub fn live_venues() -> Vec<VenueInfo> {
    let v = |id: &str, name: &str, models: &str, fee_bps: u32, kind: &str| VenueInfo {
        id: id.into(),
        name: name.into(),
        models: models.into(),
        fee_bps,
        kind: kind.into(),
        capabilities: vec!["swaps".into(), "direction".into(), "participants".into()],
        supported: false,
    };
    vec![
        v(
            "live-pumpswap",
            "PumpSwap (live data)",
            "Real PumpSwap pools via GeckoTerminal; reserves estimated",
            25,
            "amm",
        ),
        v(
            "live-pumpfun",
            "Pump.fun (live data)",
            "Real Pump.fun bonding-curve trades via GeckoTerminal; reserves estimated",
            100,
            "launchpad",
        ),
        v(
            "live-raydium",
            "Raydium (live data)",
            "Real Raydium pools via GeckoTerminal; reserves estimated",
            25,
            "amm",
        ),
        v(
            "live-meteora",
            "Meteora (live data)",
            "Real Meteora pools via GeckoTerminal; reserves estimated",
            30,
            "amm",
        ),
        v(
            "live-orca",
            "Orca (live data)",
            "Real Orca pools via GeckoTerminal; reserves estimated",
            30,
            "amm",
        ),
        v(
            "live-other",
            "Other Solana DEX (live data)",
            "Other Solana DEX pools via GeckoTerminal; reserves estimated",
            30,
            "amm",
        ),
    ]
}

pub fn live_venue_ids() -> Vec<String> {
    live_venues().into_iter().map(|v| v.id).collect()
}

/// Map a GeckoTerminal dex id (e.g. `raydium-clmm`) to a live venue family.
pub fn venue_for_dex(dex: &str) -> &'static str {
    let d = dex.to_ascii_lowercase();
    if d.starts_with("pumpswap") || d.starts_with("pump-swap") {
        "live-pumpswap"
    } else if d.starts_with("pump") {
        "live-pumpfun"
    } else if d.starts_with("raydium") {
        "live-raydium"
    } else if d.starts_with("meteora") {
        "live-meteora"
    } else if d.starts_with("orca") {
        "live-orca"
    } else {
        "live-other"
    }
}

/// Map a fixture venue to the live family that it models.
pub fn live_equivalent(fixture_venue: &str) -> Option<&'static str> {
    match fixture_venue {
        "fixture-pumpfun" => Some("live-pumpfun"),
        "fixture-pumpswap" => Some("live-pumpswap"),
        "fixture-meteora" => Some("live-meteora"),
        _ => None,
    }
}

// ---------------------------------------------------------------- wire types

/// A JSON:API document as GeckoTerminal returns it. Attributes stay as
/// `Value` and are read defensively: a missing or malformed field becomes
/// `None`, never a guessed value.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct GtDoc {
    #[serde(default, deserialize_with = "one_or_many")]
    pub data: Vec<GtResource>,
    #[serde(default)]
    pub included: Vec<GtResource>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct GtResource {
    pub id: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub attributes: Value,
    #[serde(default)]
    pub relationships: Value,
}

fn one_or_many<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<GtResource>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        Many(Vec<GtResource>),
        One(Box<GtResource>),
        Null(()),
    }
    Ok(match OneOrMany::deserialize(d)? {
        OneOrMany::Many(v) => v,
        OneOrMany::One(r) => vec![*r],
        OneOrMany::Null(()) => vec![],
    })
}

fn s(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(|x| x.as_str()).map(|x| x.to_string())
}

fn f(v: &Value, k: &str) -> Option<f64> {
    let x = v.get(k)?;
    let n = match x {
        Value::String(t) => t.trim().parse::<f64>().ok()?,
        Value::Number(n) => n.as_f64()?,
        _ => return None,
    };
    n.is_finite().then_some(n)
}

fn rel_id(r: &Value, k: &str) -> Option<String> {
    r.get(k)?
        .get("data")?
        .get("id")?
        .as_str()
        .map(|x| x.to_string())
}

fn strip_network(id: &str) -> String {
    id.strip_prefix("solana_").unwrap_or(id).to_string()
}

/// Parse `YYYY-MM-DDTHH:MM:SS[.fff](Z|+00:00)` (UTC only) to epoch ms.
pub fn parse_utc_ms(t: &str) -> Option<u64> {
    let t = t.trim();
    let b = t.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' {
        return None;
    }
    let num = |a: usize, z: usize| t.get(a..z)?.parse::<i64>().ok();
    let (y, mo, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (h, mi, se) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    let rest = &t[19..];
    let (frac_ms, tz) = if let Some(r) = rest.strip_prefix('.') {
        let digits: String = r.chars().take_while(|c| c.is_ascii_digit()).collect();
        let ms = format!("{:0<3}", &digits[..digits.len().min(3)])
            .parse::<i64>()
            .ok()?;
        (ms, &r[digits.len()..])
    } else {
        (0, rest)
    };
    if !(tz == "Z" || tz == "+00:00" || tz.is_empty()) {
        return None;
    }
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || se > 60 {
        return None;
    }
    // days from civil (Howard Hinnant)
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = if y2 >= 0 { y2 } else { y2 - 399 } / 400;
    let yoe = y2 - era * 400;
    let mp = (mo + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let ms = ((days * 86_400 + h * 3_600 + mi * 60 + se) * 1_000) + frac_ms;
    u64::try_from(ms).ok()
}

/// Decimal string to atomic units, **truncating** extra fractional digits
/// (never rounding up). Rejects signs, exponents and non-digits.
pub fn decimal_to_atomic_trunc(s: &str, decimals: u32) -> Option<u128> {
    let s = s.trim();
    let (w, fr) = s.split_once('.').unwrap_or((s, ""));
    let fr = &fr[..fr.len().min(decimals as usize)];
    parse_decimal_to_atomic(format!("{w}.{fr}").trim_end_matches('.'), decimals)
}

// --------------------------------------------------------------------- pools

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LivePool {
    pub pool_address: String,
    pub name: String,
    pub dex_id: String,
    pub dex_name: Option<String>,
    pub venue: String,
    pub base_mint: String,
    pub base_symbol: String,
    pub base_name: String,
    pub base_decimals: Option<u32>,
    pub quote_mint: String,
    pub quote_symbol: String,
    pub created_ms: Option<u64>,
    /// Quote (SOL) per whole base token.
    pub price_quote: Option<f64>,
    pub price_usd: Option<f64>,
    pub quote_price_usd: Option<f64>,
    pub reserve_usd: Option<f64>,
    pub volume_usd_m5: Option<f64>,
    pub volume_usd_h1: Option<f64>,
    pub change_m5_pct: Option<f64>,
    pub change_h1_pct: Option<f64>,
    pub tx_m5: Option<u32>,
    pub tx_h1: Option<u32>,
    pub supported: bool,
    pub unsupported_reason: Option<String>,
}

fn tx_count(a: &Value, window: &str) -> Option<u32> {
    let t = a.get("transactions")?.get(window)?;
    let buys = t.get("buys")?.as_u64()?;
    let sells = t.get("sells")?.as_u64()?;
    u32::try_from(buys + sells).ok()
}

/// Parse a pool list (trending, search or multi) with `include=base_token,quote_token,dex`.
pub fn parse_pools(doc: &GtDoc) -> Vec<LivePool> {
    let find = |id: &str| doc.included.iter().find(|r| r.id == id);
    doc.data
        .iter()
        .filter(|r| r.kind == "pool" || r.kind.is_empty())
        .filter_map(|r| {
            let a = &r.attributes;
            let rel = &r.relationships;
            let pool_address = s(a, "address").unwrap_or_else(|| strip_network(&r.id));
            let base_id = rel_id(rel, "base_token")?;
            let quote_id = rel_id(rel, "quote_token")?;
            let dex_id = rel_id(rel, "dex").unwrap_or_else(|| "unknown".into());
            let base = find(&base_id).map(|x| &x.attributes);
            let quote = find(&quote_id).map(|x| &x.attributes);
            let name = s(a, "name").unwrap_or_else(|| pool_address.clone());
            let (n_base, n_quote) = name
                .split_once(" / ")
                .map(|(x, y)| (x.trim().to_string(), y.trim().to_string()))
                .unwrap_or((name.clone(), String::new()));
            let base_decimals = base
                .and_then(|b| b.get("decimals"))
                .and_then(|d| d.as_u64())
                .and_then(|d| u32::try_from(d).ok())
                .filter(|d| *d <= 18);
            let quote_mint = strip_network(&quote_id);
            let price_quote = f(a, "base_token_price_quote_token").filter(|p| *p > 0.0);
            let quote_price_usd = f(a, "quote_token_price_usd").filter(|p| *p > 0.0);
            let reserve_usd = f(a, "reserve_in_usd").filter(|p| *p > 0.0);
            let unsupported_reason = if quote_mint != WSOL_MINT {
                Some(
                    "Quote asset is not SOL; this build only paper-trades SOL-quoted pools.".into(),
                )
            } else if base_decimals.is_none() {
                Some("Token decimals are unknown; trading is blocked rather than guessed.".into())
            } else if price_quote.is_none() || quote_price_usd.is_none() || reserve_usd.is_none() {
                Some("Price or liquidity figure missing; reserves cannot be estimated.".into())
            } else {
                None
            };
            Some(LivePool {
                base_symbol: base.and_then(|b| s(b, "symbol")).unwrap_or(n_base),
                base_name: base.and_then(|b| s(b, "name")).unwrap_or_default(),
                quote_symbol: quote.and_then(|q| s(q, "symbol")).unwrap_or(n_quote),
                dex_name: find(&dex_id).and_then(|d| s(&d.attributes, "name")),
                venue: venue_for_dex(&dex_id).into(),
                base_mint: strip_network(&base_id),
                created_ms: s(a, "pool_created_at").and_then(|t| parse_utc_ms(&t)),
                price_usd: f(a, "base_token_price_usd"),
                volume_usd_m5: a.get("volume_usd").and_then(|v| f(v, "m5")),
                volume_usd_h1: a.get("volume_usd").and_then(|v| f(v, "h1")),
                change_m5_pct: a.get("price_change_percentage").and_then(|v| f(v, "m5")),
                change_h1_pct: a.get("price_change_percentage").and_then(|v| f(v, "h1")),
                tx_m5: tx_count(a, "m5"),
                tx_h1: tx_count(a, "h1"),
                supported: unsupported_reason.is_none(),
                unsupported_reason,
                pool_address,
                name,
                dex_id,
                base_decimals,
                quote_mint,
                price_quote,
                quote_price_usd,
                reserve_usd,
            })
        })
        .collect()
}

/// Estimated (base atomic, quote lamports) reserves: half of the USD
/// liquidity on each side, converted with the pool's own prices.
/// A price-based approximation; concentrated-liquidity pools differ.
pub fn estimate_reserves(p: &LivePool) -> Option<(u128, u128)> {
    let dec = p.base_decimals?;
    let quote_sol = p.reserve_usd? / 2.0 / p.quote_price_usd?;
    let base_tokens = quote_sol / p.price_quote?;
    let q = quote_sol * ONE_QUOTE as f64;
    let b = base_tokens * 10f64.powi(dec as i32);
    if !(q.is_finite() && b.is_finite()) || q < 1.0 || b < 1.0 || q > 1e30 || b > 1e36 {
        return None;
    }
    Some((b as u128, q as u128))
}

/// Explorer rows for live pools, shaped like the fixture `MarketRow` plus
/// source fields. Unverified safety is `Unknown`.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveMarketRow {
    #[serde(flatten)]
    pub row: MarketRow,
    pub pool_address: String,
    pub base_mint: String,
    pub dex: String,
    pub price_usd: Option<f64>,
    pub liquidity_usd: Option<f64>,
    pub supported: bool,
    pub unsupported_reason: Option<String>,
    pub source: &'static str,
    pub reserves_estimated: bool,
}

pub fn market_rows(pools: &[LivePool], fetched_ms: u64, now_ms: u64) -> Vec<LiveMarketRow> {
    let usd_to_lamports = |usd: Option<f64>, qp: Option<f64>| -> u128 {
        match (usd, qp) {
            (Some(u), Some(q)) if q > 0.0 && u.is_finite() && u >= 0.0 => {
                (u / q * ONE_QUOTE as f64) as u128
            }
            _ => 0,
        }
    };
    pools
        .iter()
        .map(|p| {
            let created = p.created_ms.unwrap_or(0);
            let age = now_ms.saturating_sub(fetched_ms);
            LiveMarketRow {
                row: MarketRow {
                    id: format!("live:{}", p.pool_address),
                    pool_id: p.pool_address.clone(),
                    symbol: p.base_symbol.clone(),
                    name: if p.base_name.is_empty() {
                        p.name.clone()
                    } else {
                        p.base_name.clone()
                    },
                    venue: p.venue.clone(),
                    created_ms: created,
                    age_ms: if created > 0 {
                        now_ms.saturating_sub(created)
                    } else {
                        0
                    },
                    price: p.price_quote,
                    liquidity_quote_atomic: estimate_reserves(p).map(|r| r.1).unwrap_or(0),
                    volume_5m_atomic: usd_to_lamports(p.volume_usd_m5, p.quote_price_usd),
                    volume_1h_atomic: usd_to_lamports(p.volume_usd_h1, p.quote_price_usd),
                    swaps_5m: p.tx_m5.unwrap_or(0),
                    swaps_1h: p.tx_h1.unwrap_or(0),
                    return_5m_bps: p.change_m5_pct.map(|x| x * 100.0),
                    return_1h_bps: p.change_h1_pct.map(|x| x * 100.0),
                    last_event_ms: fetched_ms,
                    data_age_ms: age,
                    freshness: if age <= 120_000 {
                        "live".into()
                    } else {
                        "stale".into()
                    },
                    safety: "Unknown".into(),
                },
                pool_address: p.pool_address.clone(),
                base_mint: p.base_mint.clone(),
                dex: p.dex_name.clone().unwrap_or_else(|| p.dex_id.clone()),
                price_usd: p.price_usd,
                liquidity_usd: p.reserve_usd,
                supported: p.supported,
                unsupported_reason: p.unsupported_reason.clone(),
                source: SOURCE_ID,
                reserves_estimated: true,
            }
        })
        .collect()
}

// -------------------------------------------------------------------- trades

#[derive(Clone, Debug, PartialEq)]
pub struct GtTrade {
    pub id: String,
    pub block: u64,
    pub block_time_ms: Option<u64>,
    pub tx_hash: String,
    pub from_address: String,
    pub kind: String,
    pub from_mint: String,
    pub to_mint: String,
    pub from_amount: String,
    pub to_amount: String,
    pub ix_index: u16,
    pub anomalous: bool,
}

/// Parse a `/pools/{address}/trades` document. Unparseable rows are dropped
/// and counted in the second return value.
pub fn parse_trades(doc: &GtDoc) -> (Vec<GtTrade>, usize) {
    let mut bad = 0;
    let mut out = Vec::with_capacity(doc.data.len());
    for r in &doc.data {
        let a = &r.attributes;
        let parsed = (|| {
            let block = a.get("block_number")?.as_u64()?;
            // id: solana_{block}_{tx}_{eventIndex}_{n}
            let parts: Vec<&str> = r.id.split('_').collect();
            let ix_index = parts
                .get(3)
                .and_then(|x| x.parse::<u64>().ok())
                .map(|x| x.min(u16::MAX as u64) as u16)
                .unwrap_or(0);
            Some(GtTrade {
                id: r.id.clone(),
                block,
                block_time_ms: s(a, "block_timestamp").and_then(|t| parse_utc_ms(&t)),
                tx_hash: s(a, "tx_hash")?,
                from_address: s(a, "tx_from_address").unwrap_or_default(),
                kind: s(a, "kind")?,
                from_mint: s(a, "from_token_address")?,
                to_mint: s(a, "to_token_address")?,
                from_amount: s(a, "from_token_amount")?,
                to_amount: s(a, "to_token_amount")?,
                ix_index,
                anomalous: a
                    .get("is_anomalous")
                    .and_then(|x| x.as_bool())
                    .unwrap_or(false),
            })
        })();
        match parsed {
            Some(t) => out.push(t),
            None => bad += 1,
        }
    }
    (out, bad)
}

/// FNV-1a 64: a stable, non-cryptographic participant id for unique-trader
/// counts. The address itself is not stored in events.
pub fn participant_id(addr: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in addr.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FeedCounters {
    pub polls: u64,
    pub trades_seen: u64,
    pub swaps_emitted: u64,
    pub duplicates_skipped: u64,
    pub anomalous_skipped: u64,
    pub unparseable_skipped: u64,
    pub possible_gaps: u64,
}

/// What one poll of a pool produced.
#[derive(Clone, Debug, Default)]
pub struct PollBatch {
    /// Swap events in on-chain order (block, event index); `seq` is left at 0
    /// for the session to assign.
    pub events: Vec<MarketEvent>,
    /// True on the first poll: the seen-set was seeded and history before
    /// the session start was intentionally not replayed.
    pub seeded: bool,
    /// A full page with no overlap: trades between polls may be missing.
    pub possible_gap: bool,
    /// Median and maximum block-time→receipt lag of the new trades, ms.
    pub lag_p50_ms: Option<u64>,
    pub lag_max_ms: Option<u64>,
}

/// Per-session, per-pool normalizer: dedupe, ordering, gap detection and an
/// estimated-reserve walk that keeps `k` constant.
#[derive(Clone, Debug)]
pub struct PoolFeed {
    pub inst: u32,
    pub venue: u16,
    pub base_mint: String,
    pub base_decimals: u32,
    k: f64,
    base_reserve: u128,
    quote_reserve: u128,
    seen: HashSet<String>,
    seen_order: VecDeque<String>,
    polls: u64,
    pub counters: FeedCounters,
}

impl PoolFeed {
    pub fn new(inst: u32, venue: u16, pool: &LivePool) -> Option<Self> {
        let (b, q) = estimate_reserves(pool)?;
        Some(PoolFeed {
            inst,
            venue,
            base_mint: pool.base_mint.clone(),
            base_decimals: pool.base_decimals?,
            k: b as f64 * q as f64,
            base_reserve: b,
            quote_reserve: q,
            seen: HashSet::new(),
            seen_order: VecDeque::new(),
            polls: 0,
            counters: FeedCounters::default(),
        })
    }

    pub fn reserves(&self) -> (u128, u128) {
        (self.base_reserve, self.quote_reserve)
    }

    /// Re-anchor the reserve estimate from a fresh pool snapshot (liquidity
    /// changes are not visible in the trade feed).
    pub fn reanchor(&mut self, pool: &LivePool) -> Option<(u128, u128)> {
        let (b, q) = estimate_reserves(pool)?;
        self.k = b as f64 * q as f64;
        self.base_reserve = b;
        self.quote_reserve = q;
        Some((b, q))
    }

    fn remember(&mut self, id: &str) -> bool {
        if !self.seen.insert(id.to_string()) {
            return false;
        }
        self.seen_order.push_back(id.to_string());
        while self.seen_order.len() > SEEN_CAP {
            if let Some(old) = self.seen_order.pop_front() {
                self.seen.remove(&old);
            }
        }
        true
    }

    pub fn ingest(&mut self, trades: &[GtTrade], unparseable: usize, receipt_ms: u64) -> PollBatch {
        self.polls += 1;
        self.counters.polls += 1;
        self.counters.unparseable_skipped += unparseable as u64;
        let mut batch = PollBatch::default();
        if self.polls == 1 {
            for t in trades {
                self.remember(&t.id);
            }
            batch.seeded = true;
            return batch;
        }
        let overlap = trades.iter().any(|t| self.seen.contains(&t.id));
        if trades.len() >= TRADES_PAGE && !overlap {
            batch.possible_gap = true;
            self.counters.possible_gaps += 1;
        }
        let mut fresh: Vec<&GtTrade> = Vec::new();
        for t in trades {
            if self.seen.contains(&t.id) {
                self.counters.duplicates_skipped += 1;
            } else {
                fresh.push(t);
            }
        }
        fresh.sort_by(|a, b| {
            (a.block, a.ix_index, &a.tx_hash).cmp(&(b.block, b.ix_index, &b.tx_hash))
        });
        let mut lags = Vec::new();
        for t in fresh {
            self.remember(&t.id);
            self.counters.trades_seen += 1;
            if t.anomalous {
                self.counters.anomalous_skipped += 1;
                continue;
            }
            match self.make_event(t, receipt_ms) {
                Some(ev) => {
                    if let Some(bt) = t.block_time_ms {
                        lags.push(receipt_ms.saturating_sub(bt));
                    }
                    self.counters.swaps_emitted += 1;
                    batch.events.push(ev);
                }
                None => self.counters.unparseable_skipped += 1,
            }
        }
        if !lags.is_empty() {
            lags.sort_unstable();
            batch.lag_p50_ms = Some(lags[lags.len() / 2]);
            batch.lag_max_ms = lags.last().copied();
        }
        batch
    }

    fn make_event(&mut self, t: &GtTrade, receipt_ms: u64) -> Option<MarketEvent> {
        let dec = self.base_decimals;
        let (side, base_amt, quote_amt) = match t.kind.as_str() {
            "buy" if t.from_mint == WSOL_MINT && t.to_mint == self.base_mint => (
                Side::Buy,
                decimal_to_atomic_trunc(&t.to_amount, dec)?,
                decimal_to_atomic_trunc(&t.from_amount, QUOTE_DECIMALS)?,
            ),
            "sell" if t.from_mint == self.base_mint && t.to_mint == WSOL_MINT => (
                Side::Sell,
                decimal_to_atomic_trunc(&t.from_amount, dec)?,
                decimal_to_atomic_trunc(&t.to_amount, QUOTE_DECIMALS)?,
            ),
            _ => return None,
        };
        if base_amt == 0 || quote_amt == 0 {
            return None;
        }
        // Walk the estimated reserves to the trade's execution price, k const.
        let p = quote_amt as f64 / base_amt as f64;
        let nb = (self.k / p).sqrt();
        let nq = (self.k * p).sqrt();
        if nb.is_finite() && nq.is_finite() && nb >= 1.0 && nq >= 1.0 {
            self.base_reserve = nb as u128;
            self.quote_reserve = nq as u128;
        }
        Some(MarketEvent {
            schema_version: EVENT_SCHEMA_VERSION,
            seq: 0,
            source_id: SOURCE_NUM,
            venue: self.venue,
            inst: self.inst,
            source_time_ms: t.block_time_ms,
            receipt_time_ms: receipt_ms,
            slot: t.block,
            signature: t.tx_hash.clone(),
            ix_index: t.ix_index,
            commitment: Commitment::Unknown,
            ordering: OrderingQuality::SlotOnly,
            payload: EventPayload::Swap {
                side,
                trader: participant_id(&t.from_address),
                base_amount: base_amt,
                quote_amount: quote_amt,
                base_reserve_after: self.base_reserve,
                quote_reserve_after: self.quote_reserve,
            },
        })
    }
}

/// Build the dataset shell for a live paper session: venue registry, the
/// selected pools as instruments, and an interval of `[start, end)`. Events
/// arrive later from polling; the returned discovery events seed reserves.
pub fn live_dataset(pools: &[LivePool], start_ms: u64, end_ms: u64) -> (Dataset, Vec<MarketEvent>) {
    let venues = live_venues();
    let mut instruments = Vec::new();
    let mut discovered = Vec::new();
    for (i, p) in pools.iter().enumerate() {
        let venue = venues
            .iter()
            .position(|v| v.id == p.venue)
            .unwrap_or(venues.len() - 1) as u16;
        instruments.push(InstrumentMeta {
            id: format!("live:{}", p.pool_address),
            pool_id: p.pool_address.clone(),
            symbol: p.base_symbol.chars().take(24).collect(),
            name: p.base_name.chars().take(64).collect(),
            venue,
            base_decimals: p.base_decimals.unwrap_or(0),
            quote_asset: QUOTE_ASSET.into(),
            created_ms: p.created_ms.unwrap_or(0),
            safety: "Unknown".into(),
        });
        if let Some((b, q)) = estimate_reserves(p) {
            discovered.push(MarketEvent {
                schema_version: EVENT_SCHEMA_VERSION,
                seq: 0,
                source_id: SOURCE_NUM,
                venue,
                inst: i as u32,
                source_time_ms: None,
                receipt_time_ms: start_ms,
                slot: 0,
                signature: String::new(),
                ix_index: 0,
                commitment: Commitment::Unknown,
                ordering: OrderingQuality::SlotOnly,
                payload: EventPayload::InstrumentDiscovered {
                    base_reserve: b,
                    quote_reserve: q,
                },
            });
        }
    }
    let hash = sha256_prefixed(
        canonical_json(&serde_json::json!({"pools": pools, "start": start_ms, "end": end_ms}))
            .as_bytes(),
    );
    let manifest = DatasetManifest {
        id: "live-geckoterminal".into(),
        version: format!("session-{start_ms}"),
        hash,
        seed: 0,
        generator_version: "n/a (live capture)".into(),
        rng_version: "n/a".into(),
        synthetic: false,
        label: "Live market data (GeckoTerminal)".into(),
        source: "GeckoTerminal public API (api.geckoterminal.com), polled trades".into(),
        interval_start_ms: start_ms,
        interval_end_ms: end_ms,
        event_schema_version: EVENT_SCHEMA_VERSION,
        event_count: 0,
        instrument_count: instruments.len(),
        ordering_quality: "slot_only: block number + event index; block times have 1 s precision".into(),
        missing_intervals: vec![],
        universe_rule: "Pools the user selected at session start".into(),
        includes_failed_instruments: false,
        license: "GeckoTerminal API terms of use; captured data is not redistributed".into(),
        notes: vec![
            "Trades are real on-chain swaps reported by GeckoTerminal; commitment level is not stated by the source.".into(),
            "Pool reserves are estimated from USD liquidity and price (price-based approximation), not read from chain.".into(),
            "Fills are simulated by the paper engine. No order is sent anywhere.".into(),
            "Receipt time is the local poll time, so data age includes polling delay.".into(),
        ],
    };
    (
        Dataset {
            manifest,
            venues,
            instruments,
            events: vec![],
        },
        discovered,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> GtDoc {
        let p = format!("{}/../../fixtures/live/{name}", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
    }

    #[test]
    fn parses_iso_times() {
        assert_eq!(parse_utc_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            parse_utc_ms("2026-12-18T17:00:32Z"),
            Some(1_797_613_232_000)
        );
        assert_eq!(
            parse_utc_ms("2026-12-18T17:00:32.250Z"),
            Some(1_797_613_232_250)
        );
        assert_eq!(parse_utc_ms("2026-12-18T17:00:32+05:00"), None);
        assert_eq!(parse_utc_ms("garbage"), None);
    }

    #[test]
    fn truncates_extra_decimals_never_rounds_up() {
        assert_eq!(decimal_to_atomic_trunc("1.2345679", 6), Some(1_234_567));
        assert_eq!(
            decimal_to_atomic_trunc("6032.35136", 6),
            Some(6_032_351_360)
        );
        assert_eq!(decimal_to_atomic_trunc("7", 9), Some(7_000_000_000));
        assert_eq!(decimal_to_atomic_trunc("-1", 9), None);
        assert_eq!(decimal_to_atomic_trunc("1e-5", 9), None);
    }

    #[test]
    fn dex_families() {
        assert_eq!(venue_for_dex("pumpswap"), "live-pumpswap");
        assert_eq!(venue_for_dex("pump-fun"), "live-pumpfun");
        assert_eq!(venue_for_dex("raydium-clmm"), "live-raydium");
        assert_eq!(venue_for_dex("meteora-dlmm"), "live-meteora");
        assert_eq!(venue_for_dex("whirlpool"), "live-other");
        assert!(live_venues().iter().all(|v| !v.supported));
    }

    #[test]
    fn recorded_pools_contract() {
        let pools = parse_pools(&fixture("gt-trending-sample.json"));
        assert_eq!(pools.len(), 3);
        let sak = &pools[0];
        assert_eq!(
            sak.pool_address,
            "9WTHZuyJwCXwxKaunPaowBwv3iFdBGeEuBS9GykLPHmp"
        );
        assert_eq!(sak.base_symbol, "SAKURA");
        assert_eq!(sak.base_decimals, Some(6));
        assert_eq!(sak.venue, "live-pumpswap");
        assert_eq!(sak.dex_name.as_deref(), Some("PumpSwap"));
        assert!(sak.supported);
        assert_eq!(sak.tx_m5, Some(100)); // 60 buys + 40 sells in the recording
                                          // Non-SOL quote is listed but not tradable in paper sessions.
        let wbtc = &pools[1];
        assert!(!wbtc.supported);
        assert!(wbtc
            .unsupported_reason
            .as_deref()
            .unwrap()
            .contains("not SOL"));
        let rows = market_rows(&pools, 1_000, 2_000);
        assert!(rows.iter().all(|r| r.row.safety == "Unknown"));
        assert_eq!(rows[0].row.data_age_ms, 1_000);
    }

    #[test]
    fn reserve_estimate_matches_price() {
        let pools = parse_pools(&fixture("gt-trending-sample.json"));
        let p = &pools[0];
        let (b, q) = estimate_reserves(p).unwrap();
        let implied = spot_price(b, q, 6).unwrap();
        let rel = (implied - p.price_quote.unwrap()).abs() / p.price_quote.unwrap();
        assert!(rel < 1e-6, "implied {implied} vs {:?}", p.price_quote);
        // Half of the USD liquidity, in SOL, sits on the quote side.
        let sol = q as f64 / 1e9;
        let expect = p.reserve_usd.unwrap() / 2.0 / p.quote_price_usd.unwrap();
        assert!((sol - expect).abs() < 1e-3, "{sol} vs {expect}");
    }

    #[test]
    fn recorded_trades_contract() {
        let pools = parse_pools(&fixture("gt-trending-sample.json"));
        let (trades, bad) = parse_trades(&fixture("gt-trades-sample.json"));
        assert_eq!(bad, 0);
        assert_eq!(trades.len(), 6);
        let t0 = &trades[0];
        assert_eq!(t0.block, 483_079_241);
        assert_eq!(t0.ix_index, 40);
        assert_eq!(t0.kind, "buy");

        let mut feed = PoolFeed::new(0, 0, &pools[0]).unwrap();
        // First poll seeds only: no backfilled history.
        let first = feed.ingest(&trades[2..], 0, 10_000);
        assert!(first.seeded && first.events.is_empty());
        // Second poll: the two newer trades are new, the rest are duplicates.
        let now = t0.block_time_ms.unwrap() + 4_000;
        let b = feed.ingest(&trades, 0, now);
        assert_eq!(b.events.len(), 2);
        assert_eq!(feed.counters.duplicates_skipped, 4);
        assert!(!b.possible_gap);
        // Oldest first, on-chain order.
        let k = |e: &MarketEvent| (e.slot, e.ix_index);
        assert!(k(&b.events[0]) <= k(&b.events[1]));
        let ev = b.events.iter().find(|e| e.signature == t0.tx_hash).unwrap();
        match &ev.payload {
            EventPayload::Swap {
                side,
                base_amount,
                quote_amount,
                ..
            } => {
                assert_eq!(*side, Side::Buy);
                assert_eq!(*quote_amount, 99_306_242); // 0.099306242 SOL
                assert_eq!(*base_amount, 6_032_351_360); // 6032.35136 SAKURA
            }
            _ => panic!("expected swap"),
        }
        assert_eq!(ev.commitment, Commitment::Unknown);
        assert_eq!(ev.ordering, OrderingQuality::SlotOnly);
        assert_eq!(ev.receipt_time_ms, now);
        assert!(b.lag_max_ms.unwrap() >= 4_000);
        // Same page again: nothing new.
        assert!(feed.ingest(&trades, 0, now + 1).events.is_empty());
    }

    #[test]
    fn full_page_without_overlap_is_a_possible_gap() {
        let pools = parse_pools(&fixture("gt-trending-sample.json"));
        let (trades, _) = parse_trades(&fixture("gt-trades-sample.json"));
        let mut feed = PoolFeed::new(0, 0, &pools[0]).unwrap();
        feed.ingest(&trades[..1], 0, 1);
        let mut page = Vec::new();
        for i in 0..TRADES_PAGE {
            let mut t = trades[1].clone();
            t.id = format!("synthetic_{i}");
            page.push(t);
        }
        let b = feed.ingest(&page, 0, 2);
        assert!(b.possible_gap);
        assert_eq!(feed.counters.possible_gaps, 1);
    }

    #[test]
    fn wrong_mint_or_anomalous_trades_are_skipped() {
        let pools = parse_pools(&fixture("gt-trending-sample.json"));
        let (trades, _) = parse_trades(&fixture("gt-trades-sample.json"));
        let mut feed = PoolFeed::new(0, 0, &pools[0]).unwrap();
        feed.ingest(&[], 0, 1);
        let mut a = trades[0].clone();
        a.anomalous = true;
        let mut w = trades[1].clone();
        w.to_mint = "SomethingElse111".into();
        w.from_mint = "SomethingElse111".into();
        let b = feed.ingest(&[a, w], 0, 2);
        assert!(b.events.is_empty());
        assert_eq!(feed.counters.anomalous_skipped, 1);
        assert_eq!(feed.counters.unparseable_skipped, 1);
    }

    #[test]
    fn live_dataset_is_not_synthetic_and_safety_unknown() {
        let pools = parse_pools(&fixture("gt-trending-sample.json"));
        let sol: Vec<_> = pools.into_iter().filter(|p| p.supported).collect();
        let (ds, disc) = live_dataset(&sol, 1_000, 2_000);
        assert!(!ds.manifest.synthetic);
        assert_eq!(ds.instruments.len(), 2);
        assert_eq!(disc.len(), 2);
        assert!(ds
            .instruments
            .iter()
            .all(|i| i.safety == "Unknown" && i.quote_asset == "SOL"));
        assert_eq!(
            ds.venues[ds.instruments[0].venue as usize].id,
            "live-pumpswap"
        );
    }
}
