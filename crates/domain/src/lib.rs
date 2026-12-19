//! Core domain contracts shared by every crate: market events, quantities,
//! deterministic PRNG, canonical hashing and the virtual clock.
//!
//! Money and token quantities are integer atomic units (`u128`). They cross
//! JSON boundaries as decimal strings to avoid JavaScript precision loss.

pub mod atomic;
pub mod canonical;
pub mod event;
pub mod rng;

pub use atomic::{format_atomic, parse_decimal_to_atomic, Atomic};
pub use canonical::{canonical_json, sha256_hex, sha256_prefixed};
pub use event::*;
pub use rng::Xoshiro256;

/// Quote asset used by synthetic fixtures. Decimals mirror SOL (9).
pub const QUOTE_ASSET: &str = "SOL";
pub const QUOTE_DECIMALS: u32 = 9;
pub const ONE_QUOTE: u128 = 1_000_000_000;

/// Execution mode. Live is a typed variant so it can be refused explicitly;
/// there is no live adapter in this build.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Backtest,
    DemoReplay,
    /// Real market data, simulated fills and virtual funds. Never signs.
    LivePaper,
    Live,
}

impl Mode {
    pub fn label(&self) -> &'static str {
        match self {
            Mode::Backtest => "Historical replay (synthetic fixture)",
            Mode::DemoReplay => "Demo replay",
            Mode::LivePaper => "Live paper",
            Mode::Live => "Live",
        }
    }
}
