//! Feature registry: every feature a strategy may reference, with units,
//! parameters and warm-up semantics. Unknown features are rejected.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    /// Quote units per whole base token (analytical, f64).
    Price,
    /// Integer quote atomic units (lamport-like).
    QuoteAtomic,
    Count,
    /// Basis points (1% = 100 bps).
    Bps,
    DurationMs,
    /// Bounded oscillator 0..=100 (RSI).
    Index,
}

impl Unit {
    pub fn literal_type(&self) -> &'static str {
        match self {
            Unit::Price => "price",
            Unit::QuoteAtomic => "quote_atomic",
            Unit::Count => "count",
            Unit::Bps => "bps",
            Unit::DurationMs => "duration_ms",
            Unit::Index => "index",
        }
    }
}

/// Runtime feature value. Quote amounts stay integers for exact comparison.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Atomic(u128),
    Num(f64),
}

impl Serialize for Value {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Value::Atomic(v) => s.serialize_str(&v.to_string()),
            Value::Num(v) => {
                if v.is_finite() {
                    s.serialize_f64(*v)
                } else {
                    s.serialize_none()
                }
            }
        }
    }
}

impl Value {
    pub fn as_f64(&self) -> f64 {
        match self {
            Value::Atomic(v) => *v as f64,
            Value::Num(v) => *v,
        }
    }
}

/// Fully parameterized feature identity. Shared across strategies so each
/// distinct feature is maintained once per instrument.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "feature", rename_all = "snake_case")]
pub enum FeatureKey {
    Price,
    LiquidityQuote,
    MarketAge,
    DataAge,
    SwapCount {
        window_ms: u64,
    },
    VolumeQuote {
        window_ms: u64,
    },
    BuyCount {
        window_ms: u64,
    },
    SellCount {
        window_ms: u64,
    },
    BuyVolumeQuote {
        window_ms: u64,
    },
    SellVolumeQuote {
        window_ms: u64,
    },
    UniqueTraders {
        window_ms: u64,
    },
    Return {
        window_ms: u64,
    },
    Sma {
        interval_ms: u64,
        period: u32,
    },
    Ema {
        interval_ms: u64,
        period: u32,
    },
    Rsi {
        interval_ms: u64,
        period: u32,
    },
    Atr {
        interval_ms: u64,
        period: u32,
    },
    Macd {
        interval_ms: u64,
        fast: u32,
        slow: u32,
    },
    MacdSignal {
        interval_ms: u64,
        fast: u32,
        slow: u32,
        signal: u32,
    },
    BollingerUpper {
        interval_ms: u64,
        period: u32,
        std_dev_x100: u32,
    },
    BollingerLower {
        interval_ms: u64,
        period: u32,
        std_dev_x100: u32,
    },
}

impl FeatureKey {
    pub fn unit(&self) -> Unit {
        use FeatureKey::*;
        match self {
            Price
            | Sma { .. }
            | Ema { .. }
            | Atr { .. }
            | Macd { .. }
            | MacdSignal { .. }
            | BollingerUpper { .. }
            | BollingerLower { .. } => Unit::Price,
            LiquidityQuote
            | VolumeQuote { .. }
            | BuyVolumeQuote { .. }
            | SellVolumeQuote { .. } => Unit::QuoteAtomic,
            MarketAge | DataAge => Unit::DurationMs,
            SwapCount { .. } | BuyCount { .. } | SellCount { .. } | UniqueTraders { .. } => {
                Unit::Count
            }
            Return { .. } => Unit::Bps,
            Rsi { .. } => Unit::Index,
        }
    }

    pub fn name(&self) -> &'static str {
        use FeatureKey::*;
        match self {
            Price => "price",
            LiquidityQuote => "liquidity_quote",
            MarketAge => "market_age",
            DataAge => "data_age",
            SwapCount { .. } => "swap_count",
            VolumeQuote { .. } => "volume_quote",
            BuyCount { .. } => "buy_count",
            SellCount { .. } => "sell_count",
            BuyVolumeQuote { .. } => "buy_volume_quote",
            SellVolumeQuote { .. } => "sell_volume_quote",
            UniqueTraders { .. } => "unique_traders",
            Return { .. } => "return",
            Sma { .. } => "sma",
            Ema { .. } => "ema",
            Rsi { .. } => "rsi",
            Atr { .. } => "atr",
            Macd { .. } => "macd",
            MacdSignal { .. } => "macd_signal",
            BollingerUpper { .. } => "bollinger_upper",
            BollingerLower { .. } => "bollinger_lower",
        }
    }

    pub fn window_ms(&self) -> Option<u64> {
        use FeatureKey::*;
        match self {
            SwapCount { window_ms }
            | VolumeQuote { window_ms }
            | BuyCount { window_ms }
            | SellCount { window_ms }
            | BuyVolumeQuote { window_ms }
            | SellVolumeQuote { window_ms }
            | UniqueTraders { window_ms }
            | Return { window_ms } => Some(*window_ms),
            _ => None,
        }
    }

    pub fn interval_ms(&self) -> Option<u64> {
        use FeatureKey::*;
        match self {
            Sma { interval_ms, .. }
            | Ema { interval_ms, .. }
            | Rsi { interval_ms, .. }
            | Atr { interval_ms, .. }
            | Macd { interval_ms, .. }
            | MacdSignal { interval_ms, .. }
            | BollingerUpper { interval_ms, .. }
            | BollingerLower { interval_ms, .. } => Some(*interval_ms),
            _ => None,
        }
    }

    /// Number of closed candles required before the value exists.
    pub fn warmup_candles(&self) -> u32 {
        use FeatureKey::*;
        match self {
            Sma { period, .. }
            | Ema { period, .. }
            | BollingerUpper { period, .. }
            | BollingerLower { period, .. } => *period,
            Rsi { period, .. } | Atr { period, .. } => period + 1,
            Macd { slow, .. } => *slow,
            MacdSignal { slow, signal, .. } => slow + signal,
            _ => 0,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureSpec {
    pub name: &'static str,
    pub label: &'static str,
    pub unit: Unit,
    pub params: Vec<&'static str>,
    pub description: &'static str,
    pub warmup: &'static str,
    pub missing: &'static str,
    pub source: &'static str,
}

pub fn feature_catalog() -> Vec<FeatureSpec> {
    let w = vec!["windowMs"];
    let ind = vec!["intervalMs", "period"];
    vec![
        FeatureSpec { name: "price", label: "Price", unit: Unit::Price, params: vec![], description: "Last observed pool spot price, quote per whole token, from reserves after the latest event.", warmup: "First pool state", missing: "Unknown before the first pool state", source: "pool reserves" },
        FeatureSpec { name: "liquidity_quote", label: "Pool liquidity", unit: Unit::QuoteAtomic, params: vec![], description: "Quote-side reserve of the pool in atomic units.", warmup: "First pool state", missing: "Unknown before the first pool state", source: "pool reserves" },
        FeatureSpec { name: "market_age", label: "Market age", unit: Unit::DurationMs, params: vec![], description: "Time since the instrument was discovered.", warmup: "Discovery event", missing: "Unknown if discovery was not observed", source: "instrument discovery" },
        FeatureSpec { name: "data_age", label: "Data age", unit: Unit::DurationMs, params: vec![], description: "Time since the last event observed for this instrument.", warmup: "First event", missing: "Unknown before first event", source: "receipt clock" },
        FeatureSpec { name: "swap_count", label: "Swap count", unit: Unit::Count, params: w.clone(), description: "Number of swaps in a rolling event-time window.", warmup: "One full window after first observation", missing: "Unknown until a full window has been observed", source: "swaps" },
        FeatureSpec { name: "volume_quote", label: "Volume", unit: Unit::QuoteAtomic, params: w.clone(), description: "Quote volume of swaps in a rolling window.", warmup: "One full window", missing: "Unknown until a full window has been observed", source: "swaps" },
        FeatureSpec { name: "buy_count", label: "Buy count", unit: Unit::Count, params: w.clone(), description: "Buy swaps in a rolling window (direction known from fixture swaps).", warmup: "One full window", missing: "Unknown until a full window has been observed", source: "swaps" },
        FeatureSpec { name: "sell_count", label: "Sell count", unit: Unit::Count, params: w.clone(), description: "Sell swaps in a rolling window.", warmup: "One full window", missing: "Unknown until a full window has been observed", source: "swaps" },
        FeatureSpec { name: "buy_volume_quote", label: "Buy volume", unit: Unit::QuoteAtomic, params: w.clone(), description: "Quote volume of buys in a rolling window.", warmup: "One full window", missing: "Unknown until a full window has been observed", source: "swaps" },
        FeatureSpec { name: "sell_volume_quote", label: "Sell volume", unit: Unit::QuoteAtomic, params: w.clone(), description: "Quote volume of sells in a rolling window.", warmup: "One full window", missing: "Unknown until a full window has been observed", source: "swaps" },
        FeatureSpec { name: "unique_traders", label: "Unique traders", unit: Unit::Count, params: w.clone(), description: "Distinct participant identifiers in a rolling window.", warmup: "One full window", missing: "Unknown until a full window has been observed", source: "swaps (participant id)" },
        FeatureSpec { name: "return", label: "Price change", unit: Unit::Bps, params: w, description: "Percentage price change over a rolling window, in basis points.", warmup: "Price observed at least one window ago", missing: "Unknown without a price at or before the window start", source: "pool reserves" },
        FeatureSpec { name: "sma", label: "SMA", unit: Unit::Price, params: ind.clone(), description: "Simple moving average of candle closes.", warmup: "`period` closed candles", missing: "Unknown during warm-up", source: "derived candles" },
        FeatureSpec { name: "ema", label: "EMA", unit: Unit::Price, params: ind.clone(), description: "Exponential moving average of candle closes, seeded with the SMA.", warmup: "`period` closed candles", missing: "Unknown during warm-up", source: "derived candles" },
        FeatureSpec { name: "rsi", label: "RSI", unit: Unit::Index, params: ind.clone(), description: "Wilder relative strength index (0–100).", warmup: "`period + 1` closed candles", missing: "Unknown during warm-up", source: "derived candles" },
        FeatureSpec { name: "atr", label: "ATR", unit: Unit::Price, params: ind.clone(), description: "Wilder average true range.", warmup: "`period + 1` closed candles", missing: "Unknown during warm-up", source: "derived candles" },
        FeatureSpec { name: "macd", label: "MACD line", unit: Unit::Price, params: vec!["intervalMs", "fast", "slow"], description: "EMA(fast) − EMA(slow) of candle closes.", warmup: "`slow` closed candles", missing: "Unknown during warm-up", source: "derived candles" },
        FeatureSpec { name: "macd_signal", label: "MACD signal", unit: Unit::Price, params: vec!["intervalMs", "fast", "slow", "signal"], description: "EMA(signal) of the MACD line.", warmup: "`slow + signal` closed candles", missing: "Unknown during warm-up", source: "derived candles" },
        FeatureSpec { name: "bollinger_upper", label: "Bollinger upper", unit: Unit::Price, params: vec!["intervalMs", "period", "stdDevX100"], description: "SMA + k·σ of closes (population σ, k = stdDevX100/100).", warmup: "`period` closed candles", missing: "Unknown during warm-up", source: "derived candles" },
        FeatureSpec { name: "bollinger_lower", label: "Bollinger lower", unit: Unit::Price, params: vec!["intervalMs", "period", "stdDevX100"], description: "SMA − k·σ of closes.", warmup: "`period` closed candles", missing: "Unknown during warm-up", source: "derived candles" },
    ]
}

pub const ALLOWED_INTERVALS_MS: [u64; 3] = [15_000, 60_000, 300_000];
pub const MIN_WINDOW_MS: u64 = 1_000;
pub const MAX_WINDOW_MS: u64 = 86_400_000;
