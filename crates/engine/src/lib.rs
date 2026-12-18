//! Deterministic event-driven engine shared by historical replay and demo
//! paper sessions. Only the clock/source/execution adapter differ between
//! modes; the evaluator, sizing, risk reservations and order state machine
//! are identical. Live mode is refused by the mock signer.

pub mod engine;
pub mod metrics;
pub mod optimize;
pub mod types;

pub use engine::{run_backtest, Engine};
pub use metrics::Metrics;
pub use optimize::{run_experiment, ExperimentRequest, ExperimentResult};
pub use types::*;

pub const ENGINE_VERSION: &str = "engine-0.1.0";
