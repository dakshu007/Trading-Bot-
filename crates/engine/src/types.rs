use serde::{Deserialize, Serialize};
use studio_domain::atomic::{as_str, signed_str};
use studio_domain::Mode;
use studio_risk::{ReasonCode, StopState};
use studio_simulator::{FillOutcome, Quote};
use studio_strategy::{Tri, Value};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunConfig {
    pub mode: Mode,
    pub seed: u64,
    #[serde(with = "as_str")]
    pub initial_capital_atomic: u128,
    pub cost_profile_id: String,
    /// Entries are only allowed in [entry_start_ms, entry_end_ms).
    #[serde(default)]
    pub entry_start_ms: Option<u64>,
    #[serde(default)]
    pub entry_end_ms: Option<u64>,
    /// Stop processing at this receipt time (exclusive).
    #[serde(default)]
    pub stop_at_ms: Option<u64>,
    pub warmup_ms: u64,
    pub skip_trace_every: u32,
    pub max_traces: usize,
    pub equity_sample_ms: u64,
    /// In-sample / out-of-sample split as a fraction (bps) of the run interval.
    pub in_sample_bps: u32,
    /// Sensitivity overrides applied on top of the cost profile.
    #[serde(default)]
    pub latency_override_ms: Option<u64>,
    #[serde(default)]
    pub failure_override_ppm: Option<u32>,
}

impl Default for RunConfig {
    fn default() -> Self {
        RunConfig {
            mode: Mode::Backtest,
            seed: 42,
            initial_capital_atomic: 10_000_000_000,
            cost_profile_id: "fixture-cost-v1".into(),
            entry_start_ms: None,
            entry_end_ms: None,
            stop_at_ms: None,
            warmup_ms: 10 * 60_000,
            skip_trace_every: 2_000,
            max_traces: 1_500,
            equity_sample_ms: 60_000,
            in_sample_bps: 7_000,
            latency_override_ms: None,
            failure_override_ppm: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OrderState {
    IntentCreated,
    RiskReserved,
    QuoteReady,
    Authorized,
    Submitted,
    Observed,
    Finalized,
    Blocked,
    Rejected,
    Expired,
    Failed,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StateChange {
    pub state: OrderState,
    pub t_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Order {
    pub id: String,
    pub idempotency_key: String,
    pub inst: u32,
    pub symbol: String,
    pub side: String,
    pub purpose: String,
    pub created_ms: u64,
    pub arrival_ms: u64,
    pub quote: Quote,
    pub states: Vec<StateChange>,
    pub outcome: Option<FillOutcome>,
    pub trace_id: String,
    pub simulated: bool,
    #[serde(skip)]
    pub reservation_id: u64,
}

impl Order {
    pub fn state(&self) -> OrderState {
        self.states
            .last()
            .map(|s| s.state)
            .unwrap_or(OrderState::IntentCreated)
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleTrace {
    pub rule_id: String,
    pub description: String,
    pub left: Option<Value>,
    pub right: Option<Value>,
    pub result: Tri,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureSnapshot {
    pub feature: String,
    pub value: Option<Value>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RiskOutcome {
    pub allowed: bool,
    pub code: Option<ReasonCode>,
    pub message: String,
    pub evidence: Vec<(String, String)>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionTrace {
    pub id: String,
    pub t_ms: u64,
    pub event_seq: u64,
    pub inst: u32,
    pub symbol: String,
    /// entry | exit | skip | lifecycle
    pub kind: String,
    /// enter | exit | skip_false | skip_unknown | blocked | info
    pub decision: String,
    pub summary: String,
    pub strategy_hash: String,
    pub rules: Vec<RuleTrace>,
    pub features: Vec<FeatureSnapshot>,
    pub risk: Option<RiskOutcome>,
    pub order_id: Option<String>,
    /// Wall-clock evaluation time; excluded from deterministic hashes.
    pub eval_ns: Option<u64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Position {
    pub inst: u32,
    pub symbol: String,
    #[serde(with = "as_str")]
    pub qty_base: u128,
    #[serde(with = "as_str")]
    pub cost_atomic: u128,
    pub entry_ms: u64,
    pub entry_price: f64,
    pub peak_price: f64,
    pub mark_price: Option<f64>,
    #[serde(with = "as_str")]
    pub mark_value_atomic: u128,
    #[serde(with = "signed_str")]
    pub unrealized_atomic: i128,
    pub exit_attempts: u32,
    pub next_exit_ms: u64,
    pub exit_blocked: bool,
    pub entry_order: String,
    pub stale_mark: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClosedTrade {
    pub inst: u32,
    pub symbol: String,
    pub entry_ms: u64,
    pub exit_ms: u64,
    pub entry_price: f64,
    pub exit_price: f64,
    #[serde(with = "as_str")]
    pub cost_atomic: u128,
    #[serde(with = "as_str")]
    pub proceeds_atomic: u128,
    #[serde(with = "as_str")]
    pub fees_atomic: u128,
    #[serde(with = "signed_str")]
    pub pnl_atomic: i128,
    pub return_bps: f64,
    pub exit_reason: String,
    pub entry_order: String,
    pub exit_order: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EquityPoint {
    pub t_ms: u64,
    #[serde(with = "as_str")]
    pub equity_atomic: u128,
    #[serde(with = "as_str")]
    pub cash_atomic: u128,
    #[serde(with = "as_str")]
    pub positions_atomic: u128,
    pub drawdown_bps: u32,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Counters {
    pub events: u64,
    pub swaps: u64,
    pub evaluations: u64,
    pub skip_false: u64,
    pub skip_unknown: u64,
    pub skip_warmup: u64,
    pub skip_universe: u64,
    pub entry_signals: u64,
    pub exit_signals: u64,
    pub risk_blocks: u64,
    pub intents: u64,
    pub fills: u64,
    pub failed: u64,
    pub expired: u64,
    pub feed_gaps: u64,
    pub traces_sampled_out: u64,
    /// Events dropped because their sequence was already processed.
    pub duplicates_dropped: u64,
    /// Events dropped because they arrived behind the engine's watermark.
    pub late_dropped: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LatencySummary {
    pub stage: String,
    pub samples: u64,
    pub p50_ns: u64,
    pub p95_ns: u64,
    pub p99_ns: u64,
    pub p999_ns: Option<u64>,
    pub max_ns: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerBalance {
    pub account: String,
    pub asset: String,
    #[serde(with = "signed_str")]
    pub amount: i128,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hashes {
    pub strategy: String,
    pub dataset: String,
    pub config: String,
    pub decisions: String,
    pub ledger: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunResult {
    pub engine_version: String,
    pub mode: Mode,
    pub mode_label: String,
    pub data_label: String,
    pub synthetic: bool,
    pub config: RunConfig,
    pub interval_start_ms: u64,
    pub interval_end_ms: u64,
    pub warmup_end_ms: u64,
    pub processed_until_ms: u64,
    pub completed: bool,
    pub cancelled: bool,
    pub metrics: crate::metrics::Metrics,
    pub in_sample: crate::metrics::PartitionMetrics,
    pub out_of_sample: crate::metrics::PartitionMetrics,
    pub equity: Vec<EquityPoint>,
    pub trades: Vec<ClosedTrade>,
    pub open_positions: Vec<Position>,
    pub orders: Vec<Order>,
    pub traces: Vec<DecisionTrace>,
    pub counters: Counters,
    pub risk_blocks: Vec<(String, u64)>,
    pub ledger_balances: Vec<LedgerBalance>,
    pub ledger_entries: usize,
    pub hashes: Hashes,
    pub latency: Vec<LatencySummary>,
    pub limitations: Vec<String>,
    pub stop_state: StopState,
    pub wall_ms: u64,
    pub events_per_sec: f64,
}
