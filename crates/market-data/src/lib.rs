//! Market data contracts, venue registry and the deterministic synthetic
//! fixture generator. Everything produced here is labeled synthetic.

pub mod fixture;
pub mod live;
pub mod snapshot;

use serde::{Deserialize, Serialize};
use studio_domain::{InstrumentMeta, MarketEvent, VenueInfo};

pub use fixture::{generate, FixtureConfig, GENERATOR_VERSION};
pub use snapshot::{candles, market_snapshot, Candle, MarketRow};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MissingInterval {
    pub venue: String,
    pub start_ms: u64,
    pub end_ms: u64,
    pub reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DatasetManifest {
    pub id: String,
    pub version: String,
    pub hash: String,
    pub seed: u64,
    pub generator_version: String,
    pub rng_version: String,
    pub synthetic: bool,
    pub label: String,
    pub source: String,
    /// Inclusive start.
    pub interval_start_ms: u64,
    /// Exclusive end.
    pub interval_end_ms: u64,
    pub event_schema_version: u16,
    pub event_count: usize,
    pub instrument_count: usize,
    pub ordering_quality: String,
    pub missing_intervals: Vec<MissingInterval>,
    pub universe_rule: String,
    pub includes_failed_instruments: bool,
    pub license: String,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Dataset {
    pub manifest: DatasetManifest,
    pub venues: Vec<VenueInfo>,
    pub instruments: Vec<InstrumentMeta>,
    pub events: Vec<MarketEvent>,
}

impl Dataset {
    pub fn venue_index(&self, id: &str) -> Option<u16> {
        self.venues
            .iter()
            .position(|v| v.id == id)
            .map(|i| i as u16)
    }
    pub fn instrument_index(&self, id: &str) -> Option<u32> {
        self.instruments
            .iter()
            .position(|v| v.id == id)
            .map(|i| i as u32)
    }
}

/// Registered venues. Fixture venues model the mechanics of real venue
/// families; `supported: false` means no real venue integration exists.
pub fn venue_registry() -> Vec<VenueInfo> {
    vec![
        VenueInfo {
            id: "fixture-pumpfun".into(),
            name: "Fixture launchpad".into(),
            models: "Pump.fun-style bonding-curve launches (approximated as constant product)"
                .into(),
            fee_bps: 100,
            kind: "launchpad".into(),
            capabilities: vec![
                "swaps".into(),
                "discovery".into(),
                "direction".into(),
                "participants".into(),
            ],
            supported: false,
        },
        VenueInfo {
            id: "fixture-pumpswap".into(),
            name: "Fixture AMM".into(),
            models: "PumpSwap-style constant-product AMM pools".into(),
            fee_bps: 25,
            kind: "amm".into(),
            capabilities: vec![
                "swaps".into(),
                "liquidity".into(),
                "direction".into(),
                "participants".into(),
            ],
            supported: false,
        },
        VenueInfo {
            id: "fixture-meteora".into(),
            name: "Fixture dynamic pool".into(),
            models: "Meteora-style pools (approximated as constant product)".into(),
            fee_bps: 30,
            kind: "amm".into(),
            capabilities: vec![
                "swaps".into(),
                "liquidity".into(),
                "direction".into(),
                "participants".into(),
            ],
            supported: false,
        },
    ]
}
