//! Independent risk gate. Evaluated outside strategy/AI code; the most
//! restrictive of account and strategy limits applies. Denials carry a
//! typed reason code and evidence. Reservations are two-phase so concurrent
//! intents can never overspend the account.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use studio_domain::atomic::as_str;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RiskPolicy {
    #[serde(with = "as_str")]
    pub budget_atomic: u128,
    #[serde(with = "as_str")]
    pub fee_reserve_atomic: u128,
    #[serde(with = "as_str")]
    pub max_order_atomic: u128,
    pub max_open_positions: u32,
    #[serde(with = "as_str")]
    pub max_total_exposure_atomic: u128,
    #[serde(with = "as_str")]
    pub max_instrument_exposure_atomic: u128,
    #[serde(with = "as_str")]
    pub daily_loss_limit_atomic: u128,
    pub max_drawdown_bps: u32,
    pub max_slippage_bps: u32,
    pub max_data_age_ms: u64,
    pub max_orders_per_minute: u32,
    pub cooldown_ms: u64,
}

impl RiskPolicy {
    /// Default account-level policy for a virtual account of `budget`.
    pub fn account_default(budget: u128) -> Self {
        RiskPolicy {
            budget_atomic: budget,
            fee_reserve_atomic: 50_000_000, // 0.05 SOL kept for fees
            max_order_atomic: budget / 4,
            max_open_positions: 5,
            max_total_exposure_atomic: budget * 3 / 4,
            max_instrument_exposure_atomic: budget / 4,
            daily_loss_limit_atomic: budget / 5,
            max_drawdown_bps: 2_500,
            max_slippage_bps: 1_000,
            max_data_age_ms: 60_000,
            max_orders_per_minute: 30,
            cooldown_ms: 0,
        }
    }

    /// Most restrictive combination of two policies.
    pub fn tighten(&self, other: &RiskPolicy) -> RiskPolicy {
        RiskPolicy {
            budget_atomic: self.budget_atomic.min(other.budget_atomic),
            fee_reserve_atomic: self.fee_reserve_atomic.max(other.fee_reserve_atomic),
            max_order_atomic: self.max_order_atomic.min(other.max_order_atomic),
            max_open_positions: self.max_open_positions.min(other.max_open_positions),
            max_total_exposure_atomic: self
                .max_total_exposure_atomic
                .min(other.max_total_exposure_atomic),
            max_instrument_exposure_atomic: self
                .max_instrument_exposure_atomic
                .min(other.max_instrument_exposure_atomic),
            daily_loss_limit_atomic: self
                .daily_loss_limit_atomic
                .min(other.daily_loss_limit_atomic),
            max_drawdown_bps: self.max_drawdown_bps.min(other.max_drawdown_bps),
            max_slippage_bps: self.max_slippage_bps.min(other.max_slippage_bps),
            max_data_age_ms: self.max_data_age_ms.min(other.max_data_age_ms),
            max_orders_per_minute: self.max_orders_per_minute.min(other.max_orders_per_minute),
            cooldown_ms: self.cooldown_ms.max(other.cooldown_ms),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReasonCode {
    EmergencyStop,
    StrategyStopped,
    EntriesPaused,
    LiveTradingDisabled,
    StaleData,
    FeedGap,
    DuplicateIntent,
    MaxOpenPositions,
    Cooldown,
    OrderRate,
    MaxOrderSize,
    InsufficientFunds,
    MaxExposure,
    MaxInstrumentExposure,
    DailyLossLimit,
    DrawdownLimit,
    SlippageLimit,
    NoQuote,
}

impl ReasonCode {
    pub fn label(&self) -> &'static str {
        use ReasonCode::*;
        match self {
            EmergencyStop => "Emergency stop is engaged",
            StrategyStopped => "Strategy is stopped",
            EntriesPaused => "New entries are paused",
            LiveTradingDisabled => "Live trading is disabled in this build",
            StaleData => "Market data is too old",
            FeedGap => "Feed gap: data for this venue is incomplete",
            DuplicateIntent => "An order for this instrument is already in flight",
            MaxOpenPositions => "Maximum open positions reached",
            Cooldown => "Cooldown after the last entry has not elapsed",
            OrderRate => "Order rate limit reached",
            MaxOrderSize => "Order larger than the maximum order size",
            InsufficientFunds => "Not enough available virtual funds (including fee reserve)",
            MaxExposure => "Total exposure limit reached",
            MaxInstrumentExposure => "Per-instrument exposure limit reached",
            DailyLossLimit => "Daily realized loss limit reached",
            DrawdownLimit => "Equity drawdown limit reached",
            SlippageLimit => "Expected price impact exceeds slippage tolerance",
            NoQuote => "No valid executable quote",
        }
    }
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Denial {
    pub code: ReasonCode,
    pub message: String,
    pub evidence: Vec<(String, String)>,
}

fn deny(code: ReasonCode, evidence: Vec<(&str, String)>) -> Denial {
    Denial {
        code,
        message: code.label().to_string(),
        evidence: evidence
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StopState {
    pub entries_paused: bool,
    pub strategy_stopped: bool,
    pub emergency: bool,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Reservation {
    pub id: u64,
    pub inst: u32,
    #[serde(with = "as_str")]
    pub amount_atomic: u128,
    pub is_entry: bool,
}

#[derive(Clone, Debug)]
pub struct EntryCheck {
    pub inst: u32,
    pub amount_atomic: u128,
    pub now_ms: u64,
    pub data_age_ms: Option<u64>,
    pub feed_gap: bool,
    pub impact_bps: Option<u32>,
    pub spendable_atomic: u128,
    pub equity_atomic: u128,
    pub open_positions: u32,
}

#[derive(Clone, Debug)]
pub struct ExitCheck {
    pub inst: u32,
    pub now_ms: u64,
    pub data_age_ms: Option<u64>,
    pub feed_gap: bool,
    pub has_quote: bool,
}

#[derive(Clone, Debug)]
pub struct RiskEngine {
    pub policy: RiskPolicy,
    pub stop: StopState,
    reserved_entries: u128,
    exposure: HashMap<u32, u128>,
    total_exposure: u128,
    active: HashSet<u32>,
    reservations: HashMap<u64, Reservation>,
    next_id: u64,
    order_times: VecDeque<u64>,
    last_entry: HashMap<u32, u64>,
    day: u64,
    day_realized: i128,
    peak_equity: u128,
    pub denials: HashMap<ReasonCode, u64>,
}

const DAY_MS: u64 = 86_400_000;

impl RiskEngine {
    pub fn new(policy: RiskPolicy) -> Self {
        let peak = policy.budget_atomic;
        RiskEngine {
            policy,
            stop: StopState::default(),
            reserved_entries: 0,
            exposure: HashMap::new(),
            total_exposure: 0,
            active: HashSet::new(),
            reservations: HashMap::new(),
            next_id: 1,
            order_times: VecDeque::new(),
            last_entry: HashMap::new(),
            day: 0,
            day_realized: 0,
            peak_equity: peak,
            denials: HashMap::new(),
        }
    }

    pub fn has_active_intent(&self, inst: u32) -> bool {
        self.active.contains(&inst)
    }

    pub fn exposure(&self) -> u128 {
        self.total_exposure
    }

    fn record(&mut self, d: Denial) -> Result<Reservation, Denial> {
        *self.denials.entry(d.code).or_insert(0) += 1;
        Err(d)
    }

    pub fn observe_equity(&mut self, equity: u128) {
        self.peak_equity = self.peak_equity.max(equity);
    }

    pub fn drawdown_bps(&self, equity: u128) -> u32 {
        if self.peak_equity == 0 || equity >= self.peak_equity {
            0
        } else {
            ((self.peak_equity - equity) * 10_000 / self.peak_equity) as u32
        }
    }

    fn roll_day(&mut self, now: u64) {
        let d = now / DAY_MS;
        if d != self.day {
            self.day = d;
            self.day_realized = 0;
        }
    }

    /// Check and reserve budget for a new entry.
    pub fn check_entry(&mut self, c: &EntryCheck) -> Result<Reservation, Denial> {
        let p = self.policy.clone();
        self.roll_day(c.now_ms);
        if self.stop.emergency {
            return self.record(deny(ReasonCode::EmergencyStop, vec![]));
        }
        if self.stop.strategy_stopped {
            return self.record(deny(ReasonCode::StrategyStopped, vec![]));
        }
        if self.stop.entries_paused {
            return self.record(deny(ReasonCode::EntriesPaused, vec![]));
        }
        if c.feed_gap {
            return self.record(deny(ReasonCode::FeedGap, vec![]));
        }
        match c.data_age_ms {
            None => {
                return self.record(deny(
                    ReasonCode::StaleData,
                    vec![("dataAgeMs", "unknown".into())],
                ))
            }
            Some(a) if a > p.max_data_age_ms => {
                return self.record(deny(
                    ReasonCode::StaleData,
                    vec![
                        ("dataAgeMs", a.to_string()),
                        ("maxDataAgeMs", p.max_data_age_ms.to_string()),
                    ],
                ))
            }
            _ => {}
        }
        if self.active.contains(&c.inst) {
            return self.record(deny(ReasonCode::DuplicateIntent, vec![]));
        }
        let pending_entries = self.reservations.values().filter(|r| r.is_entry).count() as u32;
        if c.open_positions + pending_entries >= p.max_open_positions {
            return self.record(deny(
                ReasonCode::MaxOpenPositions,
                vec![
                    ("open", (c.open_positions + pending_entries).to_string()),
                    ("max", p.max_open_positions.to_string()),
                ],
            ));
        }
        if let Some(last) = self.last_entry.get(&c.inst) {
            if c.now_ms < last + p.cooldown_ms {
                return self.record(deny(
                    ReasonCode::Cooldown,
                    vec![("remainingMs", (last + p.cooldown_ms - c.now_ms).to_string())],
                ));
            }
        }
        while let Some(t) = self.order_times.front() {
            if *t + 60_000 <= c.now_ms {
                self.order_times.pop_front();
            } else {
                break;
            }
        }
        if self.order_times.len() as u32 >= p.max_orders_per_minute {
            return self.record(deny(
                ReasonCode::OrderRate,
                vec![("ordersLastMinute", self.order_times.len().to_string())],
            ));
        }
        if c.amount_atomic > p.max_order_atomic {
            return self.record(deny(
                ReasonCode::MaxOrderSize,
                vec![
                    ("amount", c.amount_atomic.to_string()),
                    ("max", p.max_order_atomic.to_string()),
                ],
            ));
        }
        if c.amount_atomic + p.fee_reserve_atomic > c.spendable_atomic {
            return self.record(deny(
                ReasonCode::InsufficientFunds,
                vec![
                    ("spendable", c.spendable_atomic.to_string()),
                    (
                        "needed",
                        (c.amount_atomic + p.fee_reserve_atomic).to_string(),
                    ),
                ],
            ));
        }
        if self.total_exposure + self.reserved_entries + c.amount_atomic
            > p.max_total_exposure_atomic
        {
            return self.record(deny(
                ReasonCode::MaxExposure,
                vec![
                    (
                        "exposure",
                        (self.total_exposure + self.reserved_entries).to_string(),
                    ),
                    ("max", p.max_total_exposure_atomic.to_string()),
                ],
            ));
        }
        let inst_exp = self.exposure.get(&c.inst).copied().unwrap_or(0);
        if inst_exp + c.amount_atomic > p.max_instrument_exposure_atomic {
            return self.record(deny(
                ReasonCode::MaxInstrumentExposure,
                vec![("exposure", inst_exp.to_string())],
            ));
        }
        if self.day_realized < 0 && self.day_realized.unsigned_abs() >= p.daily_loss_limit_atomic {
            return self.record(deny(
                ReasonCode::DailyLossLimit,
                vec![("realizedToday", self.day_realized.to_string())],
            ));
        }
        let dd = self.drawdown_bps(c.equity_atomic);
        if dd >= p.max_drawdown_bps {
            return self.record(deny(
                ReasonCode::DrawdownLimit,
                vec![
                    ("drawdownBps", dd.to_string()),
                    ("maxBps", p.max_drawdown_bps.to_string()),
                ],
            ));
        }
        match c.impact_bps {
            None => return self.record(deny(ReasonCode::NoQuote, vec![])),
            Some(i) if i > p.max_slippage_bps => {
                return self.record(deny(
                    ReasonCode::SlippageLimit,
                    vec![
                        ("impactBps", i.to_string()),
                        ("maxBps", p.max_slippage_bps.to_string()),
                    ],
                ))
            }
            _ => {}
        }
        let r = Reservation {
            id: self.next_id,
            inst: c.inst,
            amount_atomic: c.amount_atomic,
            is_entry: true,
        };
        self.next_id += 1;
        self.reserved_entries += c.amount_atomic;
        self.active.insert(c.inst);
        self.order_times.push_back(c.now_ms);
        self.last_entry.insert(c.inst, c.now_ms);
        self.reservations.insert(r.id, r.clone());
        Ok(r)
    }

    /// Protective exits are not blocked by cooldown, entry budget or pauses,
    /// but still need valid data and must respect the emergency stop.
    pub fn check_exit(&mut self, c: &ExitCheck) -> Result<Reservation, Denial> {
        self.roll_day(c.now_ms);
        if self.stop.emergency {
            return self.record(deny(ReasonCode::EmergencyStop, vec![]));
        }
        if self.active.contains(&c.inst) {
            return self.record(deny(ReasonCode::DuplicateIntent, vec![]));
        }
        if c.feed_gap {
            return self.record(deny(ReasonCode::FeedGap, vec![]));
        }
        if !c.has_quote {
            return self.record(deny(ReasonCode::NoQuote, vec![]));
        }
        if let Some(a) = c.data_age_ms {
            // exits tolerate older data than entries but not unbounded staleness
            if a > self.policy.max_data_age_ms.saturating_mul(10).max(300_000) {
                return self.record(deny(
                    ReasonCode::StaleData,
                    vec![("dataAgeMs", a.to_string())],
                ));
            }
        }
        let r = Reservation {
            id: self.next_id,
            inst: c.inst,
            amount_atomic: 0,
            is_entry: false,
        };
        self.next_id += 1;
        self.active.insert(c.inst);
        self.reservations.insert(r.id, r.clone());
        Ok(r)
    }

    /// Entry filled: reservation becomes exposure.
    pub fn commit_entry(&mut self, res_id: u64, cost_atomic: u128) {
        if let Some(r) = self.reservations.remove(&res_id) {
            self.reserved_entries -= r.amount_atomic;
            self.active.remove(&r.inst);
            *self.exposure.entry(r.inst).or_insert(0) += cost_atomic;
            self.total_exposure += cost_atomic;
        }
    }

    /// Exit filled: exposure released and realized P&L recorded.
    pub fn commit_exit(&mut self, res_id: u64, released_cost: u128, realized: i128, now: u64) {
        if let Some(r) = self.reservations.remove(&res_id) {
            self.active.remove(&r.inst);
            let e = self.exposure.entry(r.inst).or_insert(0);
            *e = e.saturating_sub(released_cost);
            self.total_exposure = self.total_exposure.saturating_sub(released_cost);
            self.roll_day(now);
            self.day_realized += realized;
        }
    }

    /// Failed/expired attempt: release without exposure change.
    pub fn release(&mut self, res_id: u64) {
        if let Some(r) = self.reservations.remove(&res_id) {
            if r.is_entry {
                self.reserved_entries -= r.amount_atomic;
            }
            self.active.remove(&r.inst);
        }
    }

    pub fn reserved_entries(&self) -> u128 {
        self.reserved_entries
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(inst: u32, amount: u128, now: u64) -> EntryCheck {
        EntryCheck {
            inst,
            amount_atomic: amount,
            now_ms: now,
            data_age_ms: Some(100),
            feed_gap: false,
            impact_bps: Some(50),
            spendable_atomic: 10_000_000_000,
            equity_atomic: 10_000_000_000,
            open_positions: 0,
        }
    }

    fn engine() -> RiskEngine {
        RiskEngine::new(RiskPolicy::account_default(10_000_000_000))
    }

    #[test]
    fn reservations_cannot_exceed_limits() {
        let mut r = engine();
        r.policy.max_open_positions = 2;
        assert!(r.check_entry(&check(1, 1_000_000_000, 0)).is_ok());
        assert_eq!(
            r.check_entry(&check(1, 1_000_000_000, 0)).unwrap_err().code,
            ReasonCode::DuplicateIntent
        );
        assert!(r.check_entry(&check(2, 1_000_000_000, 0)).is_ok());
        // two pending entries already count toward max open positions
        assert_eq!(
            r.check_entry(&check(3, 1_000_000_000, 0)).unwrap_err().code,
            ReasonCode::MaxOpenPositions
        );
    }

    #[test]
    fn exposure_and_funds_limits() {
        let mut r = engine();
        r.policy.max_open_positions = 10;
        assert_eq!(
            r.check_entry(&check(1, 3_000_000_000, 0)).unwrap_err().code,
            ReasonCode::MaxOrderSize
        );
        let mut c = check(1, 2_000_000_000, 0);
        c.spendable_atomic = 2_000_000_000; // fee reserve not covered
        assert_eq!(
            r.check_entry(&c).unwrap_err().code,
            ReasonCode::InsufficientFunds
        );
        for i in 0..3 {
            let res = r.check_entry(&check(i, 2_500_000_000, 0)).unwrap();
            r.commit_entry(res.id, 2_500_000_000);
        }
        // 7.5 SOL exposure = max (75% of 10 SOL)
        assert_eq!(
            r.check_entry(&check(9, 100_000_000, 0)).unwrap_err().code,
            ReasonCode::MaxExposure
        );
    }

    #[test]
    fn stale_data_cooldown_and_stops() {
        let mut r = engine();
        let mut c = check(1, 100, 0);
        c.data_age_ms = Some(120_000);
        assert_eq!(r.check_entry(&c).unwrap_err().code, ReasonCode::StaleData);
        c.data_age_ms = None;
        assert_eq!(r.check_entry(&c).unwrap_err().code, ReasonCode::StaleData);
        r.policy.cooldown_ms = 10_000;
        let res = r.check_entry(&check(1, 100, 0)).unwrap();
        r.release(res.id);
        assert_eq!(
            r.check_entry(&check(1, 100, 5_000)).unwrap_err().code,
            ReasonCode::Cooldown
        );
        assert!(r.check_entry(&check(1, 100, 10_000)).is_ok());
        r.stop.entries_paused = true;
        assert_eq!(
            r.check_entry(&check(5, 100, 20_000)).unwrap_err().code,
            ReasonCode::EntriesPaused
        );
        // exits still allowed while entries are paused
        assert!(r
            .check_exit(&ExitCheck {
                inst: 7,
                now_ms: 20_000,
                data_age_ms: Some(10),
                feed_gap: false,
                has_quote: true
            })
            .is_ok());
        r.stop.emergency = true;
        assert_eq!(
            r.check_exit(&ExitCheck {
                inst: 8,
                now_ms: 20_000,
                data_age_ms: Some(10),
                feed_gap: false,
                has_quote: true
            })
            .unwrap_err()
            .code,
            ReasonCode::EmergencyStop
        );
    }

    #[test]
    fn drawdown_daily_loss_and_slippage() {
        let mut r = engine();
        r.observe_equity(10_000_000_000);
        let mut c = check(1, 100, 0);
        c.equity_atomic = 7_000_000_000;
        assert_eq!(
            r.check_entry(&c).unwrap_err().code,
            ReasonCode::DrawdownLimit
        );
        let mut c = check(1, 100, 0);
        c.impact_bps = Some(5_000);
        assert_eq!(
            r.check_entry(&c).unwrap_err().code,
            ReasonCode::SlippageLimit
        );
        let res = r.check_entry(&check(2, 1_000_000_000, 0)).unwrap();
        r.commit_entry(res.id, 1_000_000_000);
        let ex = r
            .check_exit(&ExitCheck {
                inst: 2,
                now_ms: 1,
                data_age_ms: Some(1),
                feed_gap: false,
                has_quote: true,
            })
            .unwrap();
        r.commit_exit(ex.id, 1_000_000_000, -2_500_000_000, 1);
        assert_eq!(
            r.check_entry(&check(3, 100, 2)).unwrap_err().code,
            ReasonCode::DailyLossLimit
        );
        // a new UTC day resets the daily limit
        assert!(r.check_entry(&check(3, 100, DAY_MS + 5)).is_ok());
    }

    #[test]
    fn tighten_takes_most_restrictive() {
        let a = RiskPolicy::account_default(10_000_000_000);
        let mut b = a.clone();
        b.max_open_positions = 1;
        b.cooldown_ms = 5_000;
        b.max_slippage_bps = 2_000;
        let t = a.tighten(&b);
        assert_eq!(t.max_open_positions, 1);
        assert_eq!(t.cooldown_ms, 5_000);
        assert_eq!(t.max_slippage_bps, 1_000);
    }
}
