//! Canonical normalized market event and instrument metadata.

use crate::atomic::as_str;
use serde::{Deserialize, Serialize};

pub const EVENT_SCHEMA_VERSION: u16 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Buy,
    Sell,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderingQuality {
    /// Deterministic total order (synthetic data or a single sequenced source).
    Total,
    /// Order within a slot is not established by the source.
    SlotOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedStatus {
    Healthy,
    Degraded,
    Gap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Commitment {
    Processed,
    Confirmed,
    Finalized,
    /// The source does not state the commitment level (e.g. an aggregator API).
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EventPayload {
    InstrumentDiscovered {
        #[serde(with = "as_str", rename = "baseReserve")]
        base_reserve: u128,
        #[serde(with = "as_str", rename = "quoteReserve")]
        quote_reserve: u128,
    },
    Swap {
        side: Side,
        /// Stable hashed participant identifier (synthetic in fixtures).
        trader: u64,
        #[serde(with = "as_str", rename = "baseAmount")]
        base_amount: u128,
        #[serde(with = "as_str", rename = "quoteAmount")]
        quote_amount: u128,
        #[serde(with = "as_str", rename = "baseReserveAfter")]
        base_reserve_after: u128,
        #[serde(with = "as_str", rename = "quoteReserveAfter")]
        quote_reserve_after: u128,
    },
    LiquidityChange {
        #[serde(with = "as_str", rename = "baseReserveAfter")]
        base_reserve_after: u128,
        #[serde(with = "as_str", rename = "quoteReserveAfter")]
        quote_reserve_after: u128,
        added: bool,
    },
    FeedHealth {
        status: FeedStatus,
        detail: String,
    },
}

impl EventPayload {
    pub fn kind(&self) -> &'static str {
        match self {
            EventPayload::InstrumentDiscovered { .. } => "instrument_discovered",
            EventPayload::Swap { .. } => "swap",
            EventPayload::LiquidityChange { .. } => "liquidity_change",
            EventPayload::FeedHealth { .. } => "feed_health",
        }
    }
}

/// Normalized market event. `inst` is an interned index into the dataset's
/// instrument table (u32::MAX for venue-wide events such as feed health).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketEvent {
    pub schema_version: u16,
    pub seq: u64,
    pub source_id: u16,
    pub venue: u16,
    pub inst: u32,
    /// Source (block) time; `None` when the source does not provide it.
    pub source_time_ms: Option<u64>,
    /// Local receipt time; the engine's observation clock.
    pub receipt_time_ms: u64,
    pub slot: u64,
    pub signature: String,
    pub ix_index: u16,
    pub commitment: Commitment,
    pub ordering: OrderingQuality,
    pub payload: EventPayload,
}

pub const NO_INSTRUMENT: u32 = u32::MAX;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VenueInfo {
    pub id: String,
    pub name: String,
    /// Which real venue family the fixture models. Not a claim of support.
    pub models: String,
    pub fee_bps: u32,
    pub kind: String,
    pub capabilities: Vec<String>,
    pub supported: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstrumentMeta {
    pub id: String,
    pub pool_id: String,
    pub symbol: String,
    pub name: String,
    pub venue: u16,
    pub base_decimals: u32,
    pub quote_asset: String,
    pub created_ms: u64,
    /// Token safety is never asserted by fixtures.
    pub safety: String,
}

/// Spot price in quote units per whole base token, derived from reserves.
/// Analytical value only (f64); accounting never uses it.
pub fn spot_price(base_reserve: u128, quote_reserve: u128, base_decimals: u32) -> Option<f64> {
    if base_reserve == 0 {
        return None;
    }
    let q = quote_reserve as f64 / crate::ONE_QUOTE as f64;
    let b = base_reserve as f64 / 10f64.powi(base_decimals as i32);
    Some(q / b)
}
