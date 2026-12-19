use crate::metrics::{compute_metrics, partition_metrics};
use crate::types::*;
use crate::ENGINE_VERSION;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;
use studio_domain::canonical::StreamHasher;
use studio_domain::*;
use studio_indicators::FeatureStore;
use studio_ledger::{post, Ledger};
use studio_market_data::Dataset;
use studio_risk::{EntryCheck, ExitCheck, ReasonCode, RiskEngine, RiskPolicy, StopState};
use studio_simulator::{arrival_time, cost_profile, execute, quote, CostProfile, Dir, FillOutcome};
use studio_strategy::eval::{eval_detailed, eval_fast, update_crossovers};
use studio_strategy::{Compiled, EvalScratch, Sizing, Tri, Value};

const CASH: &str = "cash";
const RESERVED: &str = "reserved";
const POSITIONS: &str = "positions";
const MARKET: &str = "market";
const FEE_VENUE: &str = "fees:venue";
const FEE_NETWORK: &str = "fees:network";
const MAX_EXIT_ATTEMPTS: u32 = 5;
const EXIT_RETRY_MS: u64 = 10_000;

/// The mock signer: the only path from an approved intent to a submission.
/// It refuses live mode unconditionally and honours the emergency stop.
pub struct MockSigner;

impl MockSigner {
    pub fn authorize(mode: Mode, stop: &StopState) -> Result<(), ReasonCode> {
        if mode == Mode::Live {
            return Err(ReasonCode::LiveTradingDisabled);
        }
        if stop.emergency {
            return Err(ReasonCode::EmergencyStop);
        }
        Ok(())
    }
}

#[derive(Default)]
struct Samples {
    eval: Vec<u32>,
    features: Vec<u32>,
    risk: Vec<u32>,
    e2e: Vec<u32>,
}

pub struct Engine {
    ds: Arc<Dataset>,
    strat: Compiled,
    pub cfg: RunConfig,
    profile: CostProfile,
    features: FeatureStore,
    feat_idx: Vec<u16>,
    pub risk: RiskEngine,
    ledger: Ledger,
    rng: Xoshiro256,
    venue_allowed: Vec<bool>,
    inst_allowed: Vec<bool>,
    trigger_swap: bool,
    trigger_liq: bool,
    cross_prev: Vec<Vec<Option<(f64, f64)>>>,
    scratch: EvalScratch,
    values: Vec<Option<Value>>,
    positions: BTreeMap<u32, Position>,
    pending: BinaryHeap<Reverse<(u64, usize)>>,
    orders: Vec<Order>,
    traces: Vec<DecisionTrace>,
    trades: Vec<ClosedTrade>,
    equity: Vec<EquityPoint>,
    pub counters: Counters,
    hasher: StreamHasher,
    samples: Samples,
    pub now: u64,
    next_sample: u64,
    trace_seq: u64,
    last_block_trace: std::collections::HashMap<(u32, ReasonCode), u64>,
    start_ms: u64,
    end_ms: u64,
    warmup_end: u64,
    pub finished: bool,
    /// Highest event sequence applied (ingestion watermark).
    last_seq: Option<u64>,
}

fn quote_value(qty: u128, base: u128, quote_r: u128) -> u128 {
    qty.saturating_mul(quote_r).checked_div(base).unwrap_or(0)
}

impl Engine {
    pub fn new(ds: Arc<Dataset>, strat: Compiled, cfg: RunConfig) -> Result<Self, String> {
        if cfg.mode == Mode::Live {
            return Err(
                "live_trading_disabled: no live execution adapter exists in this build".into(),
            );
        }
        let mut profile = cost_profile(&cfg.cost_profile_id)
            .ok_or_else(|| format!("unknown cost profile {}", cfg.cost_profile_id))?;
        if let Some(d) = cfg.latency_override_ms {
            profile.delay_ms = d;
            profile.delay_jitter_ms = 0;
        }
        if let Some(f) = cfg.failure_override_ppm {
            profile.failure_ppm = f.min(1_000_000);
        }
        let features = FeatureStore::new(&strat.features, &ds.instruments);
        let feat_idx = strat
            .features
            .iter()
            .map(|k| features.index_of(k).expect("feature registered"))
            .collect();
        let s = &strat.doc;
        let budget = cfg.initial_capital_atomic;
        let strat_policy = RiskPolicy {
            budget_atomic: budget,
            fee_reserve_atomic: 0,
            max_order_atomic: s.limits.max_order_quote_atomic,
            max_open_positions: s.limits.max_open_positions,
            max_total_exposure_atomic: budget,
            max_instrument_exposure_atomic: budget,
            daily_loss_limit_atomic: budget,
            max_drawdown_bps: 10_000,
            max_slippage_bps: s.limits.max_slippage_bps,
            max_data_age_ms: s.limits.max_data_age_ms,
            max_orders_per_minute: u32::MAX,
            cooldown_ms: s.limits.cooldown_ms,
        };
        let policy = RiskPolicy::account_default(budget).tighten(&strat_policy);
        let mut risk = RiskEngine::new(policy);
        risk.observe_equity(budget);
        let venue_allowed = ds
            .venues
            .iter()
            .map(|v| s.universe.venues.contains(&v.id))
            .collect();
        let inst_allowed = ds
            .instruments
            .iter()
            .map(|m| {
                s.universe.quote_assets.contains(&m.quote_asset)
                    && (s.universe.instruments.is_empty() || s.universe.instruments.contains(&m.id))
            })
            .collect();
        let mut ledger = Ledger::new();
        let start_ms = ds.manifest.interval_start_ms;
        ledger
            .post(
                start_ms,
                "deposit",
                "virtual-capital",
                vec![
                    post("external", QUOTE_ASSET, -(budget as i128)),
                    post(CASH, QUOTE_ASSET, budget as i128),
                ],
            )
            .map_err(|e| format!("ledger: {e:?}"))?;
        let n_inst = ds.instruments.len();
        let slots = strat.crossover_slots as usize;
        let end_ms = cfg
            .stop_at_ms
            .unwrap_or(ds.manifest.interval_end_ms)
            .min(ds.manifest.interval_end_ms);
        let warmup_end = start_ms + cfg.warmup_ms;
        let rng = Xoshiro256::seed(cfg.seed);
        let trigger_swap = s.trigger.event_kinds.iter().any(|k| k == "swap");
        let trigger_liq = s
            .trigger
            .event_kinds
            .iter()
            .any(|k| k == "liquidity_change");
        let next_sample = start_ms;
        Ok(Engine {
            ds,
            strat,
            cfg,
            profile,
            features,
            feat_idx,
            risk,
            ledger,
            rng,
            venue_allowed,
            inst_allowed,
            trigger_swap,
            trigger_liq,
            cross_prev: vec![vec![None; slots]; n_inst],
            scratch: EvalScratch::default(),
            values: Vec::new(),
            positions: BTreeMap::new(),
            pending: BinaryHeap::new(),
            orders: Vec::new(),
            traces: Vec::new(),
            trades: Vec::new(),
            equity: Vec::new(),
            counters: Counters::default(),
            hasher: StreamHasher::new(),
            samples: Samples::default(),
            now: start_ms,
            next_sample,
            trace_seq: 0,
            last_block_trace: std::collections::HashMap::new(),
            start_ms,
            end_ms,
            warmup_end,
            finished: false,
            last_seq: None,
        })
    }

    /// Advance the engine clock without a market event (live paper: wall
    /// clock moves while no trades arrive). Settles simulated executions
    /// whose arrival time has passed and samples equity. Never moves
    /// backwards, so later events with older receipt times are still dropped
    /// by the late-event policy in `step`.
    pub fn advance_clock(&mut self, t: u64) {
        let t = t.min(self.end_ms);
        if t <= self.now || self.finished {
            return;
        }
        self.now = t;
        self.process_pending(t);
        self.sample_equity(t);
    }

    pub fn dataset(&self) -> &Arc<Dataset> {
        &self.ds
    }

    pub fn strategy(&self) -> &Compiled {
        &self.strat
    }

    pub fn end_ms(&self) -> u64 {
        self.end_ms
    }

    fn sym(&self, inst: u32) -> String {
        self.ds.instruments[inst as usize].symbol.clone()
    }

    fn spendable(&self) -> u128 {
        self.ledger.balance(CASH, QUOTE_ASSET).max(0) as u128
    }

    /// Cash + reserved + positions marked at spot (not liquidation value).
    pub fn equity_parts(&self) -> (u128, u128) {
        let cash = self.ledger.balance(CASH, QUOTE_ASSET).max(0) as u128
            + self.ledger.balance(RESERVED, QUOTE_ASSET).max(0) as u128;
        let pos: u128 = self
            .positions
            .values()
            .map(|p| {
                let (b, q) = self.features.reserves(p.inst);
                quote_value(p.qty_base, b, q)
            })
            .sum();
        (cash, pos)
    }

    fn next_trace_id(&mut self) -> String {
        self.trace_seq += 1;
        format!("dt_{:06}", self.trace_seq)
    }

    fn push_trace(&mut self, t: DecisionTrace, consequential: bool) {
        if consequential {
            self.hasher.update_json(&(
                t.t_ms,
                t.event_seq,
                t.inst,
                &t.kind,
                &t.decision,
                t.risk.as_ref().and_then(|r| r.code),
                &t.order_id,
            ));
        }
        if self.traces.len() < self.cfg.max_traces {
            self.traces.push(t);
        } else {
            self.counters.traces_sampled_out += 1;
        }
    }

    fn snapshot_features(&self) -> Vec<FeatureSnapshot> {
        self.strat
            .features
            .iter()
            .zip(self.values.iter())
            .map(|(k, v)| FeatureSnapshot {
                feature: studio_strategy::describe::feature_label(k),
                value: *v,
            })
            .collect()
    }

    fn rule_traces(&self, results: &[studio_strategy::RuleResult]) -> Vec<RuleTrace> {
        results
            .iter()
            .map(|r| {
                let info = &self.strat.rules[r.rule as usize];
                RuleTrace {
                    rule_id: info.id.clone(),
                    description: info.description.clone(),
                    left: r.left,
                    right: r.right,
                    result: r.result,
                }
            })
            .collect()
    }

    /// Process every pending execution that arrives strictly before `t`.
    fn process_pending(&mut self, t: u64) {
        while let Some(Reverse((arrival, idx))) = self.pending.peek().copied() {
            if arrival >= t {
                break;
            }
            self.pending.pop();
            self.settle(idx, arrival);
        }
    }

    fn settle(&mut self, idx: usize, arrival: u64) {
        let (inst, dir, res_id) = {
            let o = &self.orders[idx];
            (o.inst, o.quote.dir, o.reservation_id)
        };
        let (b, q) = self.features.reserves(inst);
        let outcome = execute(
            &self.orders[idx].quote,
            b,
            q,
            arrival,
            &self.profile,
            &mut self.rng,
        );
        let sym = self.sym(inst);
        let oid = self.orders[idx].id.clone();
        match (&outcome, dir) {
            (
                FillOutcome::Filled {
                    amount_in,
                    amount_out,
                    venue_fee,
                    network_fee,
                },
                Dir::Buy,
            ) => {
                let (ain, aout, vf, nf) = (
                    *amount_in as i128,
                    *amount_out as i128,
                    *venue_fee as i128,
                    *network_fee as i128,
                );
                self.ledger
                    .post(
                        arrival,
                        "fill_buy",
                        &oid,
                        vec![
                            post(RESERVED, QUOTE_ASSET, -ain),
                            post(MARKET, QUOTE_ASSET, ain - vf),
                            post(FEE_VENUE, QUOTE_ASSET, vf),
                            post(CASH, QUOTE_ASSET, -nf),
                            post(FEE_NETWORK, QUOTE_ASSET, nf),
                            post(MARKET, &sym, -aout),
                            post(POSITIONS, &sym, aout),
                        ],
                    )
                    .expect("fee reserve covers network fee");
                let cost = *amount_in + *network_fee;
                let dec = self.ds.instruments[inst as usize].base_decimals;
                let price = (*amount_in as f64 / ONE_QUOTE as f64)
                    / (*amount_out as f64 / 10f64.powi(dec as i32));
                self.risk.commit_entry(res_id, cost);
                self.positions.insert(
                    inst,
                    Position {
                        inst,
                        symbol: sym.clone(),
                        qty_base: *amount_out,
                        cost_atomic: cost,
                        entry_ms: arrival,
                        entry_price: price,
                        peak_price: price,
                        mark_price: Some(price),
                        mark_value_atomic: quote_value(*amount_out, b, q),
                        unrealized_atomic: 0,
                        exit_attempts: 0,
                        next_exit_ms: 0,
                        exit_blocked: false,
                        entry_order: oid.clone(),
                        stale_mark: false,
                    },
                );
                self.counters.fills += 1;
            }
            (
                FillOutcome::Filled {
                    amount_in,
                    amount_out,
                    venue_fee,
                    network_fee,
                },
                Dir::Sell,
            ) => {
                let (ain, aout, vf, nf) = (
                    *amount_in as i128,
                    *amount_out as i128,
                    *venue_fee as i128,
                    *network_fee as i128,
                );
                self.ledger
                    .post(
                        arrival,
                        "fill_sell",
                        &oid,
                        vec![
                            post(POSITIONS, &sym, -ain),
                            post(MARKET, &sym, ain - vf),
                            post(FEE_VENUE, &sym, vf),
                            post(MARKET, QUOTE_ASSET, -aout),
                            post(CASH, QUOTE_ASSET, aout),
                            post(CASH, QUOTE_ASSET, -nf),
                            post(FEE_NETWORK, QUOTE_ASSET, nf),
                        ],
                    )
                    .expect("sale proceeds cover network fee or cash available");
                let p = self
                    .positions
                    .remove(&inst)
                    .expect("position exists for exit");
                let proceeds = *amount_out;
                let pnl = proceeds as i128 - *network_fee as i128 - p.cost_atomic as i128;
                let dec = self.ds.instruments[inst as usize].base_decimals;
                let exit_price = (*amount_out as f64 / ONE_QUOTE as f64)
                    / (*amount_in as f64 / 10f64.powi(dec as i32));
                // venue fee in tokens valued at the execution price (analytics only)
                let venue_fee_quote = if *amount_in > *venue_fee {
                    proceeds * *venue_fee / (*amount_in - *venue_fee)
                } else {
                    0
                };
                self.risk.commit_exit(res_id, p.cost_atomic, pnl, arrival);
                let purpose = self.orders[idx].purpose.clone();
                self.trades.push(ClosedTrade {
                    inst,
                    symbol: sym.clone(),
                    entry_ms: p.entry_ms,
                    exit_ms: arrival,
                    entry_price: p.entry_price,
                    exit_price,
                    cost_atomic: p.cost_atomic,
                    proceeds_atomic: proceeds,
                    fees_atomic: *network_fee + venue_fee_quote,
                    pnl_atomic: pnl,
                    return_bps: if p.cost_atomic > 0 {
                        pnl as f64 / p.cost_atomic as f64 * 10_000.0
                    } else {
                        0.0
                    },
                    exit_reason: purpose.trim_start_matches("exit:").to_string(),
                    entry_order: p.entry_order.clone(),
                    exit_order: oid.clone(),
                });
                self.counters.fills += 1;
            }
            (FillOutcome::Failed { network_fee, .. }, dir) => {
                let nf = *network_fee as i128;
                let mut postings = vec![
                    post(CASH, QUOTE_ASSET, -nf),
                    post(FEE_NETWORK, QUOTE_ASSET, nf),
                ];
                if dir == Dir::Buy {
                    let a = self.orders[idx].quote.amount_in as i128;
                    postings.extend([post(RESERVED, QUOTE_ASSET, -a), post(CASH, QUOTE_ASSET, a)]);
                }
                self.ledger
                    .post(arrival, "failed_tx", &oid, postings)
                    .expect("failed fee covered");
                self.risk.release(res_id);
                self.counters.failed += 1;
                self.note_exit_failure(inst, dir, arrival);
            }
            (FillOutcome::Expired { .. }, dir) => {
                if dir == Dir::Buy {
                    let a = self.orders[idx].quote.amount_in as i128;
                    self.ledger
                        .post(
                            arrival,
                            "release",
                            &oid,
                            vec![post(RESERVED, QUOTE_ASSET, -a), post(CASH, QUOTE_ASSET, a)],
                        )
                        .expect("release");
                }
                self.risk.release(res_id);
                self.counters.expired += 1;
                self.note_exit_failure(inst, dir, arrival);
            }
        }
        let o = &mut self.orders[idx];
        match &outcome {
            FillOutcome::Filled { .. } => {
                o.states.push(StateChange {
                    state: OrderState::Observed,
                    t_ms: arrival,
                    note: Some("simulated inclusion".into()),
                });
                o.states.push(StateChange {
                    state: OrderState::Finalized,
                    t_ms: arrival,
                    note: Some("simulated fill (not a chain observation)".into()),
                });
            }
            FillOutcome::Failed { reason, .. } => o.states.push(StateChange {
                state: OrderState::Failed,
                t_ms: arrival,
                note: Some(reason.clone()),
            }),
            FillOutcome::Expired { reason } => o.states.push(StateChange {
                state: OrderState::Expired,
                t_ms: arrival,
                note: Some(reason.clone()),
            }),
        }
        o.outcome = Some(outcome);
        self.hasher
            .update_json(&(&self.orders[idx].id, self.orders[idx].state(), arrival));
    }

    fn note_exit_failure(&mut self, inst: u32, dir: Dir, t: u64) {
        if dir != Dir::Sell {
            return;
        }
        if let Some(p) = self.positions.get_mut(&inst) {
            p.exit_attempts += 1;
            p.next_exit_ms = t + EXIT_RETRY_MS;
            if p.exit_attempts >= MAX_EXIT_ATTEMPTS {
                p.exit_blocked = true;
            }
        }
    }

    fn sample_equity(&mut self, t: u64) {
        while self.next_sample <= t {
            let (cash, pos) = self.equity_parts();
            let eq = cash + pos;
            self.risk.observe_equity(eq);
            let dd = self.risk.drawdown_bps(eq);
            self.equity.push(EquityPoint {
                t_ms: self.next_sample,
                equity_atomic: eq,
                cash_atomic: cash,
                positions_atomic: pos,
                drawdown_bps: dd,
            });
            self.next_sample += self.cfg.equity_sample_ms;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn create_order(
        &mut self,
        inst: u32,
        dir: Dir,
        purpose: &str,
        q: studio_simulator::Quote,
        res_id: u64,
        trace_id: &str,
        event_seq: u64,
    ) -> Result<usize, ReasonCode> {
        let n = self.orders.len() + 1;
        let id = format!("ord_{n:06}");
        let key = format!(
            "{}:{}:{}:{}",
            &self.strat.hash[7..19],
            event_seq,
            inst,
            purpose
        );
        let mut states = vec![
            StateChange {
                state: OrderState::IntentCreated,
                t_ms: self.now,
                note: None,
            },
            StateChange {
                state: OrderState::RiskReserved,
                t_ms: self.now,
                note: None,
            },
            StateChange {
                state: OrderState::QuoteReady,
                t_ms: self.now,
                note: Some(format!("expected impact {} bps", q.impact_bps)),
            },
        ];
        if let Err(code) = MockSigner::authorize(self.cfg.mode, &self.risk.stop) {
            states.push(StateChange {
                state: OrderState::Rejected,
                t_ms: self.now,
                note: Some(code.label().into()),
            });
            return Err(code);
        }
        states.push(StateChange {
            state: OrderState::Authorized,
            t_ms: self.now,
            note: Some("mock signer".into()),
        });
        let arrival = arrival_time(self.now, &self.profile, &mut self.rng);
        states.push(StateChange {
            state: OrderState::Submitted,
            t_ms: self.now,
            note: Some("simulated submission".into()),
        });
        self.orders.push(Order {
            id,
            idempotency_key: key,
            inst,
            symbol: self.sym(inst),
            side: if dir == Dir::Buy {
                "buy".into()
            } else {
                "sell".into()
            },
            purpose: purpose.into(),
            created_ms: self.now,
            arrival_ms: arrival,
            quote: q,
            states,
            outcome: None,
            trace_id: trace_id.into(),
            simulated: true,
            reservation_id: res_id,
        });
        let idx = self.orders.len() - 1;
        self.pending.push(Reverse((arrival, idx)));
        self.counters.intents += 1;
        Ok(idx)
    }

    /// Apply one market event. Returns false once the run is past its end.
    pub fn step(&mut self, ev: &MarketEvent) -> bool {
        if ev.receipt_time_ms >= self.end_ms {
            return false;
        }
        // Ingestion guard: the engine applies each sequence once, in order.
        // Duplicates are dropped; events behind the receipt-time watermark are
        // dropped and counted (late-event policy: no retroactive rewrites).
        if let Some(last) = self.last_seq {
            if ev.seq <= last {
                self.counters.duplicates_dropped += 1;
                return true;
            }
        }
        if ev.receipt_time_ms < self.now {
            self.counters.late_dropped += 1;
            return true;
        }
        self.last_seq = Some(ev.seq);
        let t0 = Instant::now();
        self.now = ev.receipt_time_ms;
        self.process_pending(self.now);
        self.sample_equity(self.now);
        self.features.on_event(ev);
        let t_feat = t0.elapsed().as_nanos() as u32;
        self.counters.events += 1;
        match &ev.payload {
            EventPayload::FeedHealth { status, detail } => {
                if *status != FeedStatus::Healthy {
                    self.counters.feed_gaps += 1;
                }
                let id = self.next_trace_id();
                let venue = self.ds.venues[ev.venue as usize].id.clone();
                self.push_trace(
                    DecisionTrace {
                        id,
                        t_ms: self.now,
                        event_seq: ev.seq,
                        inst: NO_INSTRUMENT,
                        symbol: venue.clone(),
                        kind: "lifecycle".into(),
                        decision: "info".into(),
                        summary: format!("Feed {:?} on {venue}: {detail}", status).to_lowercase(),
                        strategy_hash: self.strat.hash.clone(),
                        rules: vec![],
                        features: vec![],
                        risk: None,
                        order_id: None,
                        eval_ns: None,
                    },
                    true,
                );
                return true;
            }
            EventPayload::Swap { .. } => self.counters.swaps += 1,
            _ => {}
        }
        let inst = ev.inst;
        if inst == NO_INSTRUMENT {
            return true;
        }
        // mark positions & time-based exits for all positions
        self.check_exits(ev, inst);
        let triggered = match ev.payload {
            EventPayload::Swap { .. } => self.trigger_swap,
            EventPayload::LiquidityChange { .. } => self.trigger_liq,
            _ => false,
        };
        let meta = &self.ds.instruments[inst as usize];
        if !triggered
            || !self.venue_allowed[meta.venue as usize]
            || !self.inst_allowed[inst as usize]
        {
            return true;
        }
        let t1 = Instant::now();
        self.evaluate(ev, inst);
        let t_eval = t1.elapsed().as_nanos() as u32;
        if self.samples.eval.len() < 2_000_000 {
            self.samples.features.push(t_feat);
            self.samples.eval.push(t_eval);
            self.samples.e2e.push(t0.elapsed().as_nanos() as u32);
        }
        true
    }

    fn fill_values(&mut self, inst: u32) {
        let idx = std::mem::take(&mut self.feat_idx);
        let mut vals = std::mem::take(&mut self.values);
        self.features.fill(inst, &idx, self.now, &mut vals);
        self.feat_idx = idx;
        self.values = vals;
    }

    fn evaluate(&mut self, ev: &MarketEvent, inst: u32) {
        self.counters.evaluations += 1;
        let ts = Instant::now();
        self.fill_values(inst);
        let prev = &mut self.cross_prev[inst as usize];
        update_crossovers(&self.strat.entry, &self.values, prev, &mut self.scratch);
        if let Some(x) = &self.strat.exit_when {
            update_crossovers(x, &self.values, prev, &mut self.scratch);
        }
        // exit rule for an open position
        if self.positions.contains_key(&inst) {
            if let Some(x) = self.strat.exit_when.clone() {
                if eval_fast(&x, &self.values, &self.scratch) == Tri::True {
                    let mut results = vec![];
                    eval_detailed(&x, &self.values, &self.scratch, &mut results);
                    self.try_exit(ev.seq, inst, "exit:rule", results);
                }
            }
            return;
        }
        let meta = &self.ds.instruments[inst as usize];
        let age = self.now.saturating_sub(meta.created_ms);
        let u = &self.strat.doc.universe;
        if u.min_instrument_age_ms.map(|m| age < m).unwrap_or(false)
            || u.max_instrument_age_ms.map(|m| age > m).unwrap_or(false)
        {
            self.counters.skip_universe += 1;
            return;
        }
        let in_window = self
            .cfg
            .entry_start_ms
            .map(|s| self.now >= s)
            .unwrap_or(true)
            && self.cfg.entry_end_ms.map(|e| self.now < e).unwrap_or(true);
        if self.now < self.warmup_end || !in_window {
            self.counters.skip_warmup += 1;
            return;
        }
        if self.risk.has_active_intent(inst) {
            // an order for this instrument is in flight; no new intent
            return;
        }
        let r = eval_fast(&self.strat.entry, &self.values, &self.scratch);
        let eval_ns = ts.elapsed().as_nanos() as u64;
        if r != Tri::True {
            if r == Tri::False {
                self.counters.skip_false += 1;
            } else {
                self.counters.skip_unknown += 1;
            }
            let n = self.counters.skip_false + self.counters.skip_unknown;
            if self.cfg.skip_trace_every > 0 && n % self.cfg.skip_trace_every as u64 == 1 {
                let mut results = vec![];
                eval_detailed(&self.strat.entry, &self.values, &self.scratch, &mut results);
                let id = self.next_trace_id();
                let rules = self.rule_traces(&results);
                let unknown = rules.iter().filter(|r| r.result == Tri::Unknown).count();
                let failed = rules.iter().filter(|r| r.result == Tri::False).count();
                let t = DecisionTrace {
                    id,
                    t_ms: self.now,
                    event_seq: ev.seq,
                    inst,
                    symbol: self.sym(inst),
                    kind: "skip".into(),
                    decision: if r == Tri::False { "skip_false".into() } else { "skip_unknown".into() },
                    summary: format!("Sampled skip: {failed} rule(s) false, {unknown} unknown (1 in {} skips kept)", self.cfg.skip_trace_every),
                    strategy_hash: self.strat.hash.clone(),
                    rules,
                    features: self.snapshot_features(),
                    risk: None,
                    order_id: None,
                    eval_ns: Some(eval_ns),
                };
                self.push_trace(t, false);
            }
            return;
        }
        self.counters.entry_signals += 1;
        let mut results = vec![];
        eval_detailed(&self.strat.entry, &self.values, &self.scratch, &mut results);
        let rules = self.rule_traces(&results);
        let spendable = self.spendable();
        let amount = match &self.strat.doc.sizing {
            Sizing::FixedQuote { amount_atomic } => *amount_atomic,
            Sizing::BudgetBps { bps, max_atomic } => {
                (spendable.saturating_sub(self.risk.policy.fee_reserve_atomic) * *bps as u128
                    / 10_000)
                    .min(*max_atomic)
            }
        };
        let (b, q) = self.features.reserves(inst);
        let venue_fee = self.ds.venues[meta.venue as usize].fee_bps;
        let quote_opt = quote(
            Dir::Buy,
            b,
            q,
            amount,
            venue_fee,
            self.strat.doc.limits.max_slippage_bps,
            self.now,
        );
        let (cash, pos) = self.equity_parts();
        let data_age = ev.source_time_ms.map(|s| self.now.saturating_sub(s));
        let check = EntryCheck {
            inst,
            amount_atomic: amount,
            now_ms: self.now,
            data_age_ms: data_age,
            feed_gap: self.features.venue_in_gap(meta.venue),
            impact_bps: quote_opt.as_ref().map(|q| q.impact_bps),
            spendable_atomic: spendable,
            equity_atomic: cash + pos,
            open_positions: self.positions.len() as u32,
        };
        let tr0 = Instant::now();
        let decision = self.risk.check_entry(&check);
        self.samples.risk.push(tr0.elapsed().as_nanos() as u32);
        let id = self.next_trace_id();
        let features = self.snapshot_features();
        let sym = self.sym(inst);
        match decision {
            Err(d) => {
                self.counters.risk_blocks += 1;
                // keep one trace per (instrument, reason) per minute; all blocks are counted
                let key = (inst, d.code);
                if self
                    .last_block_trace
                    .get(&key)
                    .map(|t| self.now < t + 60_000)
                    .unwrap_or(false)
                {
                    self.trace_seq -= 1;
                    self.hasher
                        .update_json(&(self.now, ev.seq, inst, "blocked", d.code));
                    return;
                }
                self.last_block_trace.insert(key, self.now);
                let t = DecisionTrace {
                    id,
                    t_ms: self.now,
                    event_seq: ev.seq,
                    inst,
                    symbol: sym.clone(),
                    kind: "entry".into(),
                    decision: "blocked".into(),
                    summary: format!("Entry signal on {sym} blocked by risk: {}", d.message),
                    strategy_hash: self.strat.hash.clone(),
                    rules,
                    features,
                    risk: Some(RiskOutcome {
                        allowed: false,
                        code: Some(d.code),
                        message: d.message,
                        evidence: d.evidence,
                    }),
                    order_id: None,
                    eval_ns: Some(eval_ns),
                };
                self.push_trace(t, true);
            }
            Ok(res) => {
                let q = quote_opt.expect("risk requires a quote");
                self.ledger
                    .post(
                        self.now,
                        "reserve",
                        &format!("res_{}", res.id),
                        vec![
                            post(CASH, QUOTE_ASSET, -(amount as i128)),
                            post(RESERVED, QUOTE_ASSET, amount as i128),
                        ],
                    )
                    .expect("risk checked spendable funds");
                let order = self.create_order(inst, Dir::Buy, "entry", q, res.id, &id, ev.seq);
                let (order_id, risk_out, decision, summary) = match order {
                    Ok(idx) => (
                        Some(self.orders[idx].id.clone()),
                        RiskOutcome {
                            allowed: true,
                            code: None,
                            message: "Within all limits; budget reserved".into(),
                            evidence: vec![("reservedAtomic".into(), amount.to_string())],
                        },
                        "enter",
                        format!(
                            "All entry rules true on {sym}; buy {} SOL submitted (simulated)",
                            format_atomic(amount, QUOTE_DECIMALS)
                        ),
                    ),
                    Err(code) => {
                        self.ledger
                            .post(
                                self.now,
                                "release",
                                &format!("res_{}", res.id),
                                vec![
                                    post(RESERVED, QUOTE_ASSET, -(amount as i128)),
                                    post(CASH, QUOTE_ASSET, amount as i128),
                                ],
                            )
                            .expect("release");
                        self.risk.release(res.id);
                        (
                            None,
                            RiskOutcome {
                                allowed: false,
                                code: Some(code),
                                message: code.label().into(),
                                evidence: vec![],
                            },
                            "blocked",
                            format!("Signer refused order on {sym}: {}", code.label()),
                        )
                    }
                };
                let t = DecisionTrace {
                    id,
                    t_ms: self.now,
                    event_seq: ev.seq,
                    inst,
                    symbol: sym,
                    kind: "entry".into(),
                    decision: decision.into(),
                    summary,
                    strategy_hash: self.strat.hash.clone(),
                    rules,
                    features,
                    risk: Some(risk_out),
                    order_id,
                    eval_ns: Some(eval_ns),
                };
                self.push_trace(t, true);
            }
        }
    }

    fn check_exits(&mut self, ev: &MarketEvent, inst: u32) {
        if self.positions.is_empty() {
            return;
        }
        let ex = self.strat.doc.exits.clone();
        let insts: Vec<u32> = self.positions.keys().copied().collect();
        for pi in insts {
            let (b, q) = self.features.reserves(pi);
            let dec = self.ds.instruments[pi as usize].base_decimals;
            let price = spot_price(b, q, dec);
            let now = self.now;
            let last = self.features.last_event_ms(pi);
            let p = self.positions.get_mut(&pi).unwrap();
            p.mark_price = price;
            p.mark_value_atomic = quote_value(p.qty_base, b, q);
            p.unrealized_atomic = p.mark_value_atomic as i128 - p.cost_atomic as i128;
            p.stale_mark = last
                .map(|l| now.saturating_sub(l) > 300_000)
                .unwrap_or(true);
            if let Some(px) = price {
                if pi == inst {
                    p.peak_price = p.peak_price.max(px);
                }
            }
            if p.exit_blocked || now < p.next_exit_ms || self.risk.has_active_intent(pi) {
                continue;
            }
            let Some(px) = price else { continue };
            let chg = (px / p.entry_price - 1.0) * 10_000.0;
            let reason = if ex
                .stop_loss_bps
                .map(|s| chg <= -(s as f64))
                .unwrap_or(false)
                && pi == inst
            {
                Some("exit:stop_loss")
            } else if ex
                .trailing_stop_bps
                .map(|s| px <= p.peak_price * (1.0 - s as f64 / 10_000.0))
                .unwrap_or(false)
                && pi == inst
            {
                Some("exit:trailing_stop")
            } else if ex
                .max_hold_ms
                .map(|m| now.saturating_sub(p.entry_ms) >= m)
                .unwrap_or(false)
            {
                Some("exit:max_hold")
            } else if ex.take_profit_bps.map(|s| chg >= s as f64).unwrap_or(false) && pi == inst {
                Some("exit:take_profit")
            } else {
                None
            };
            if let Some(r) = reason {
                self.try_exit(ev.seq, pi, r, vec![]);
            }
        }
    }

    fn try_exit(
        &mut self,
        seq: u64,
        inst: u32,
        purpose: &str,
        results: Vec<studio_strategy::RuleResult>,
    ) {
        let Some(p) = self.positions.get(&inst).cloned() else {
            return;
        };
        self.counters.exit_signals += 1;
        let (b, q) = self.features.reserves(inst);
        let meta = &self.ds.instruments[inst as usize];
        let venue_fee = self.ds.venues[meta.venue as usize].fee_bps;
        let qt = quote(
            Dir::Sell,
            b,
            q,
            p.qty_base,
            venue_fee,
            self.strat.doc.limits.max_slippage_bps,
            self.now,
        );
        let data_age = self
            .features
            .last_event_ms(inst)
            .map(|l| self.now.saturating_sub(l));
        let check = ExitCheck {
            inst,
            now_ms: self.now,
            data_age_ms: data_age,
            feed_gap: self.features.venue_in_gap(meta.venue),
            has_quote: qt.is_some(),
        };
        let id = self.next_trace_id();
        let sym = self.sym(inst);
        let rules = self.rule_traces(&results);
        let change_bps = p.mark_price.map(|m| (m / p.entry_price - 1.0) * 10_000.0);
        let mut features = vec![
            FeatureSnapshot {
                feature: "Entry price".into(),
                value: Some(Value::Num(p.entry_price)),
            },
            FeatureSnapshot {
                feature: "Mark price".into(),
                value: p.mark_price.map(Value::Num),
            },
            FeatureSnapshot {
                feature: "Change since entry (bps)".into(),
                value: change_bps.map(Value::Num),
            },
            FeatureSnapshot {
                feature: "Held (ms)".into(),
                value: Some(Value::Num(self.now.saturating_sub(p.entry_ms) as f64)),
            },
        ];
        if purpose == "exit:rule" {
            features.extend(self.snapshot_features());
        }
        let label = purpose.trim_start_matches("exit:").replace('_', " ");
        match self.risk.check_exit(&check) {
            Err(d) => {
                self.counters.risk_blocks += 1;
                self.note_exit_failure(inst, Dir::Sell, self.now);
                let t = DecisionTrace {
                    id,
                    t_ms: self.now,
                    event_seq: seq,
                    inst,
                    symbol: sym.clone(),
                    kind: "exit".into(),
                    decision: "blocked".into(),
                    summary: format!("{label} exit on {sym} blocked: {}", d.message),
                    strategy_hash: self.strat.hash.clone(),
                    rules,
                    features,
                    risk: Some(RiskOutcome {
                        allowed: false,
                        code: Some(d.code),
                        message: d.message,
                        evidence: d.evidence,
                    }),
                    order_id: None,
                    eval_ns: None,
                };
                self.push_trace(t, true);
            }
            Ok(res) => {
                let qt = qt.expect("checked");
                let order = self.create_order(inst, Dir::Sell, purpose, qt, res.id, &id, seq);
                let (order_id, decision, summary, risk_out) = match order {
                    Ok(idx) => (
                        Some(self.orders[idx].id.clone()),
                        "exit",
                        format!(
                            "{} triggered on {sym}; selling full position (simulated)",
                            capitalize(&label)
                        ),
                        RiskOutcome {
                            allowed: true,
                            code: None,
                            message: "Protective exit permitted".into(),
                            evidence: vec![],
                        },
                    ),
                    Err(code) => {
                        self.risk.release(res.id);
                        (
                            None,
                            "blocked",
                            format!("Signer refused exit on {sym}: {}", code.label()),
                            RiskOutcome {
                                allowed: false,
                                code: Some(code),
                                message: code.label().into(),
                                evidence: vec![],
                            },
                        )
                    }
                };
                let t = DecisionTrace {
                    id,
                    t_ms: self.now,
                    event_seq: seq,
                    inst,
                    symbol: sym,
                    kind: "exit".into(),
                    decision: decision.into(),
                    summary,
                    strategy_hash: self.strat.hash.clone(),
                    rules,
                    features,
                    risk: Some(risk_out),
                    order_id,
                    eval_ns: None,
                };
                self.push_trace(t, true);
            }
        }
    }

    /// User-requested simulated closure of every open position (paper only).
    /// Each closure is an ordinary exit intent subject to the risk gate.
    pub fn request_closure(&mut self) -> usize {
        let insts: Vec<u32> = self.positions.keys().copied().collect();
        let seq = self.counters.events;
        let mut n = 0;
        for i in insts {
            if let Some(p) = self.positions.get_mut(&i) {
                p.exit_blocked = false;
                p.next_exit_ms = 0;
            }
            if !self.risk.has_active_intent(i) {
                self.try_exit(seq, i, "exit:manual_closure", vec![]);
                n += 1;
            }
        }
        n
    }

    pub fn last_traces(&self, n: usize) -> Vec<DecisionTrace> {
        self.traces.iter().rev().take(n).cloned().collect()
    }

    pub fn recent_orders(&self, n: usize) -> Vec<Order> {
        self.orders.iter().rev().take(n).cloned().collect()
    }

    pub fn metrics_now(&self) -> crate::metrics::Metrics {
        let positions = self.positions();
        compute_metrics(
            self.cfg.initial_capital_atomic,
            &self.equity,
            &self.trades,
            &positions,
            &self.orders,
            self.start_ms,
            self.now,
        )
    }

    pub fn venue_gap_active(&self) -> Vec<String> {
        self.ds
            .venues
            .iter()
            .enumerate()
            .filter(|(i, _)| self.features.venue_in_gap(*i as u16))
            .map(|(_, v)| v.id.clone())
            .collect()
    }

    pub fn warmup_end(&self) -> u64 {
        self.warmup_end
    }

    pub fn start_ms(&self) -> u64 {
        self.start_ms
    }

    /// Settle executions that arrive before the end of the run.
    pub fn finish(&mut self) {
        if self.finished {
            return;
        }
        let end = self.end_ms;
        self.process_pending(end);
        self.now = self.now.max(end.saturating_sub(1));
        self.sample_equity(end.saturating_sub(1));
        self.finished = true;
    }

    pub fn positions(&self) -> Vec<Position> {
        self.positions.values().cloned().collect()
    }

    pub fn orders(&self) -> &[Order] {
        &self.orders
    }

    pub fn traces(&self) -> &[DecisionTrace] {
        &self.traces
    }

    pub fn trades(&self) -> &[ClosedTrade] {
        &self.trades
    }

    pub fn equity(&self) -> &[EquityPoint] {
        &self.equity
    }

    pub fn ledger_balances(&self) -> Vec<LedgerBalance> {
        self.ledger
            .balances()
            .into_iter()
            .map(|(account, asset, amount)| LedgerBalance {
                account,
                asset,
                amount,
            })
            .collect()
    }

    pub fn ledger_head(&self) -> String {
        self.ledger.head_hash().to_string()
    }

    pub fn cash_atomic(&self) -> (u128, u128) {
        (
            self.ledger.balance(CASH, QUOTE_ASSET).max(0) as u128,
            self.ledger.balance(RESERVED, QUOTE_ASSET).max(0) as u128,
        )
    }

    pub fn latency(&self) -> Vec<LatencySummary> {
        fn summarize(stage: &str, v: &[u32]) -> LatencySummary {
            let mut s = v.to_vec();
            s.sort_unstable();
            let pct = |p: f64| -> u64 {
                if s.is_empty() {
                    0
                } else {
                    s[((s.len() as f64 - 1.0) * p).round() as usize] as u64
                }
            };
            LatencySummary {
                stage: stage.into(),
                samples: s.len() as u64,
                p50_ns: pct(0.5),
                p95_ns: pct(0.95),
                p99_ns: pct(0.99),
                p999_ns: if s.len() >= 10_000 {
                    Some(pct(0.999))
                } else {
                    None
                },
                max_ns: s.last().copied().unwrap_or(0) as u64,
            }
        }
        vec![
            summarize("feature_update", &self.samples.features),
            summarize("strategy_evaluation", &self.samples.eval),
            summarize("risk_check", &self.samples.risk),
            summarize("event_to_decision", &self.samples.e2e),
        ]
    }

    /// Build the immutable result (finishes the run first).
    pub fn result(&mut self, completed: bool, cancelled: bool, wall_ms: u64) -> RunResult {
        self.finish();
        let positions = self.positions();
        let metrics = compute_metrics(
            self.cfg.initial_capital_atomic,
            &self.equity,
            &self.trades,
            &positions,
            &self.orders,
            self.start_ms,
            self.end_ms,
        );
        let span = self.end_ms - self.warmup_end.min(self.end_ms);
        let split = self.warmup_end + span * self.cfg.in_sample_bps as u64 / 10_000;
        let in_sample = partition_metrics(
            "in_sample",
            &self.equity,
            &self.trades,
            self.warmup_end,
            split,
        );
        let out_of_sample = partition_metrics(
            "out_of_sample",
            &self.equity,
            &self.trades,
            split,
            self.end_ms,
        );
        let mut risk_blocks: Vec<(String, u64)> = self
            .risk
            .denials
            .iter()
            .map(|(k, v)| {
                (
                    serde_json::to_value(k)
                        .unwrap()
                        .as_str()
                        .unwrap()
                        .to_string(),
                    *v,
                )
            })
            .collect();
        risk_blocks.sort();
        let hasher = std::mem::take(&mut self.hasher);
        let mut limitations = vec![
            "Synthetic demo data: prices, liquidity and trades are generated locally and do not represent real markets.".to_string(),
            "Price-based approximation of pool execution: constant-product math on fixture reserves; competition, MEV and real order flow are not modelled.".to_string(),
            "Our simulated orders do not change pool reserves seen by later market events (negligible-impact assumption).".to_string(),
            "Positions open at the end are marked at spot (not liquidation value) and are not counted as realized profit.".to_string(),
        ];
        if self.counters.feed_gaps > 0 {
            limitations.push("The dataset contains a feed gap; windows overlapping it were treated as Unknown and blocked entries.".into());
        }
        let wall = wall_ms.max(1);
        RunResult {
            engine_version: ENGINE_VERSION.into(),
            mode: self.cfg.mode,
            mode_label: self.cfg.mode.label().into(),
            data_label: self.ds.manifest.label.clone(),
            synthetic: self.ds.manifest.synthetic,
            config: self.cfg.clone(),
            interval_start_ms: self.start_ms,
            interval_end_ms: self.end_ms,
            warmup_end_ms: self.warmup_end,
            processed_until_ms: self.now,
            completed,
            cancelled,
            metrics,
            in_sample,
            out_of_sample,
            equity: downsample(&self.equity, 720),
            trades: self.trades.clone(),
            open_positions: positions,
            orders: self
                .orders
                .iter()
                .rev()
                .take(3_000)
                .rev()
                .cloned()
                .collect(),
            traces: self.traces.clone(),
            counters: self.counters.clone(),
            risk_blocks,
            ledger_balances: self.ledger_balances(),
            ledger_entries: self.ledger.entries().len(),
            hashes: Hashes {
                strategy: self.strat.hash.clone(),
                dataset: self.ds.manifest.hash.clone(),
                config: sha256_prefixed(canonical_json(&self.cfg).as_bytes()),
                decisions: hasher.finish(),
                ledger: self.ledger.head_hash().to_string(),
            },
            latency: self.latency(),
            limitations,
            stop_state: self.risk.stop.clone(),
            wall_ms,
            events_per_sec: self.counters.events as f64 / (wall as f64 / 1000.0),
        }
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn downsample(v: &[EquityPoint], max: usize) -> Vec<EquityPoint> {
    if v.len() <= max {
        return v.to_vec();
    }
    let step = v.len().div_ceil(max);
    let mut out: Vec<EquityPoint> = v.iter().step_by(step).cloned().collect();
    if let Some(last) = v.last() {
        if out.last().map(|p| p.t_ms) != Some(last.t_ms) {
            out.push(last.clone());
        }
    }
    out
}

/// Run a full historical replay. `progress` receives processed event counts;
/// `cancel` stops the run early (the partial result is marked cancelled).
pub fn run_backtest(
    ds: Arc<Dataset>,
    strat: Compiled,
    cfg: RunConfig,
    progress: Option<Arc<AtomicU64>>,
    cancel: Option<Arc<AtomicBool>>,
) -> Result<RunResult, String> {
    let wall = Instant::now();
    let mut eng = Engine::new(ds.clone(), strat, cfg)?;
    let mut cancelled = false;
    for (i, ev) in ds.events.iter().enumerate() {
        if i % 4096 == 0 {
            if let Some(p) = &progress {
                p.store(i as u64, Ordering::Relaxed);
            }
            if cancel
                .as_ref()
                .map(|c| c.load(Ordering::Relaxed))
                .unwrap_or(false)
            {
                cancelled = true;
                break;
            }
        }
        if !eng.step(ev) {
            break;
        }
    }
    if let Some(p) = &progress {
        p.store(ds.events.len() as u64, Ordering::Relaxed);
    }
    let wall_ms = wall.elapsed().as_millis() as u64;
    Ok(eng.result(!cancelled, cancelled, wall_ms))
}

#[cfg(test)]
mod tests;
