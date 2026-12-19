//! Validator and compiler: wire document → canonical resolved document,
//! content hash, bounded instruction plan and readable rule list.

use crate::catalog::{FeatureKey, Unit, Value, ALLOWED_INTERVALS_MS, MAX_WINDOW_MS, MIN_WINDOW_MS};
use crate::describe;
use crate::eval::CmpOp;
use crate::schema::*;
use crate::{MAX_DEPTH, MAX_FEATURES, MAX_NODES, SCHEMA_VERSION};
use serde::Serialize;
use studio_domain::{canonical_json, sha256_prefixed, QUOTE_ASSET};

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub path: String,
    pub code: String,
    pub message: String,
}

fn issue(path: impl Into<String>, code: &str, message: impl Into<String>) -> Issue {
    Issue {
        path: path.into(),
        code: code.into(),
        message: message.into(),
    }
}

/// What the compiler needs to know about the environment.
#[derive(Clone, Debug)]
pub struct CompileContext {
    pub venues: Vec<String>,
    pub quote_assets: Vec<String>,
    pub cost_profiles: Vec<String>,
}

impl Default for CompileContext {
    fn default() -> Self {
        CompileContext {
            venues: vec![
                "fixture-pumpfun".into(),
                "fixture-pumpswap".into(),
                "fixture-meteora".into(),
                // Live-data venue families (GeckoTerminal). Data only: no
                // execution adapter; usable in live paper sessions.
                "live-pumpswap".into(),
                "live-pumpfun".into(),
                "live-raydium".into(),
                "live-meteora".into(),
                "live-orca".into(),
                "live-other".into(),
            ],
            quote_assets: vec![QUOTE_ASSET.into()],
            cost_profiles: vec![
                "fixture-cost-v1".into(),
                "fixture-cost-conservative-v1".into(),
                "fixture-cost-optimistic-v1".into(),
            ],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Slot {
    Feature { index: u16 },
    Const { value: Value },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "node", rename_all = "snake_case")]
pub enum Node {
    All {
        children: Vec<u16>,
    },
    Any {
        children: Vec<u16>,
    },
    Not {
        child: u16,
    },
    Cmp {
        op: CmpOp,
        left: Slot,
        right: Slot,
        rule: u16,
    },
    Cross {
        up: bool,
        left: Slot,
        right: Slot,
        rule: u16,
        state: u16,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Plan {
    pub nodes: Vec<Node>,
    pub root: u16,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleInfo {
    pub id: String,
    pub group: String,
    pub description: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceEstimate {
    pub nodes: usize,
    pub depth: usize,
    pub features: usize,
    pub crossover_state_slots: usize,
    pub max_window_ms: u64,
    pub est_state_bytes_per_instrument: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Compiled {
    pub doc: StrategyDoc,
    pub hash: String,
    pub features: Vec<FeatureKey>,
    pub entry: Plan,
    pub exit_when: Option<Plan>,
    pub rules: Vec<RuleInfo>,
    pub crossover_slots: u16,
    pub warnings: Vec<Issue>,
    pub resources: ResourceEstimate,
    /// Plain-language description of every non-expression rule (sizing, exits, limits).
    pub policy_lines: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationReport {
    pub valid: bool,
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
    pub hash: Option<String>,
    pub rules: Vec<RuleInfo>,
    pub policy_lines: Vec<String>,
    pub resources: Option<ResourceEstimate>,
    pub canonical: Option<StrategyDoc>,
}

impl ValidationReport {
    pub fn from_result(r: &Result<Compiled, Vec<Issue>>) -> Self {
        match r {
            Ok(c) => ValidationReport {
                valid: true,
                errors: vec![],
                warnings: c.warnings.clone(),
                hash: Some(c.hash.clone()),
                rules: c.rules.clone(),
                policy_lines: c.policy_lines.clone(),
                resources: Some(c.resources.clone()),
                canonical: Some(c.doc.clone()),
            },
            Err(errors) => ValidationReport {
                valid: false,
                errors: errors.clone(),
                warnings: vec![],
                hash: None,
                rules: vec![],
                policy_lines: vec![],
                resources: None,
                canonical: None,
            },
        }
    }
}

/// Parse JSON text into a document with a path-annotated error.
pub fn parse_doc(json: &serde_json::Value) -> Result<StrategyDoc, Vec<Issue>> {
    serde_json::from_value::<StrategyDoc>(json.clone())
        .map_err(|e| vec![issue("$", "parse_error", e.to_string())])
}

struct Builder<'a> {
    features: &'a mut Vec<FeatureKey>,
    rules: &'a mut Vec<RuleInfo>,
    errors: &'a mut Vec<Issue>,
    cross_slots: &'a mut u16,
    nodes: Vec<Node>,
    max_depth: usize,
    total_nodes: &'a mut usize,
    group: &'static str,
}

impl Builder<'_> {
    fn feature_index(&mut self, key: FeatureKey) -> u16 {
        if let Some(i) = self.features.iter().position(|k| *k == key) {
            return i as u16;
        }
        self.features.push(key);
        (self.features.len() - 1) as u16
    }

    fn build(&mut self, e: &ExprDoc, path: &str, depth: usize) -> Option<u16> {
        self.max_depth = self.max_depth.max(depth);
        *self.total_nodes += 1;
        if depth > MAX_DEPTH {
            self.errors.push(issue(
                path,
                "too_deep",
                format!("Expression nesting exceeds the maximum depth of {MAX_DEPTH}."),
            ));
            return None;
        }
        if *self.total_nodes > MAX_NODES {
            self.errors.push(issue(
                path,
                "too_many_nodes",
                format!("Strategy exceeds {MAX_NODES} expression nodes."),
            ));
            return None;
        }
        let node = match e.op.as_str() {
            "all" | "any" => {
                if e.left.is_some() || e.right.is_some() || e.child.is_some() {
                    self.errors.push(issue(
                        path,
                        "invalid_fields",
                        format!("`{}` only accepts `children`.", e.op),
                    ));
                }
                let children = match &e.children {
                    Some(c) if !c.is_empty() => c,
                    _ => {
                        self.errors.push(issue(
                            path,
                            "empty_group",
                            format!("`{}` needs at least one child rule.", e.op),
                        ));
                        return None;
                    }
                };
                let mut ids = Vec::with_capacity(children.len());
                for (i, c) in children.iter().enumerate() {
                    if let Some(id) = self.build(c, &format!("{path}.{i}"), depth + 1) {
                        ids.push(id);
                    }
                }
                if e.op == "all" {
                    Node::All { children: ids }
                } else {
                    Node::Any { children: ids }
                }
            }
            "not" => {
                let Some(child) = &e.child else {
                    self.errors
                        .push(issue(path, "missing_child", "`not` requires `child`."));
                    return None;
                };
                let id = self.build(child, &format!("{path}.not"), depth + 1)?;
                Node::Not { child: id }
            }
            "gt" | "gte" | "lt" | "lte" | "eq" | "crosses_above" | "crosses_below" => {
                if e.children.is_some() || e.child.is_some() {
                    self.errors.push(issue(
                        path,
                        "invalid_fields",
                        "Comparisons accept only `left` and `right`.",
                    ));
                }
                let (Some(l), Some(r)) = (&e.left, &e.right) else {
                    self.errors.push(issue(
                        path,
                        "missing_operand",
                        "Comparisons require both `left` and `right`.",
                    ));
                    return None;
                };
                let lo = self.operand(l, &format!("{path}.left"));
                let ro = self.operand(r, &format!("{path}.right"));
                let (Some((ls, lu, ld)), Some((rs, ru, rd))) = (lo, ro) else {
                    return None;
                };
                if lu != ru {
                    self.errors.push(issue(
                        path,
                        "unit_mismatch",
                        format!(
                            "Cannot compare {} ({}) with {} ({}).",
                            ld,
                            lu.literal_type(),
                            rd,
                            ru.literal_type()
                        ),
                    ));
                    return None;
                }
                if matches!(ls, Slot::Const { .. }) && matches!(rs, Slot::Const { .. }) {
                    self.errors.push(issue(
                        path,
                        "constant_expression",
                        "At least one side must reference a market feature.",
                    ));
                    return None;
                }
                let rule_id = self.rules.len() as u16;
                let op_text;
                let node = if e.op.starts_with("crosses") {
                    if matches!(ls, Slot::Const { .. }) {
                        self.errors.push(issue(
                            path,
                            "invalid_crossover",
                            "The left side of a crossover must be a feature.",
                        ));
                        return None;
                    }
                    let up = e.op == "crosses_above";
                    op_text = if up { "crosses above" } else { "crosses below" };
                    let state = *self.cross_slots;
                    *self.cross_slots += 1;
                    Node::Cross {
                        up,
                        left: ls,
                        right: rs,
                        rule: rule_id,
                        state,
                    }
                } else {
                    let op = match e.op.as_str() {
                        "gt" => CmpOp::Gt,
                        "gte" => CmpOp::Gte,
                        "lt" => CmpOp::Lt,
                        "lte" => CmpOp::Lte,
                        _ => CmpOp::Eq,
                    };
                    op_text = op.symbol();
                    Node::Cmp {
                        op,
                        left: ls,
                        right: rs,
                        rule: rule_id,
                    }
                };
                self.rules.push(RuleInfo {
                    id: path.to_string(),
                    group: self.group.to_string(),
                    description: format!("{ld} {op_text} {rd}"),
                });
                node
            }
            other => {
                self.errors.push(issue(path, "unknown_operation", format!("Unknown operation `{other}`. Allowed: all, any, not, gt, gte, lt, lte, eq, crosses_above, crosses_below.")));
                return None;
            }
        };
        self.nodes.push(node);
        Some((self.nodes.len() - 1) as u16)
    }

    /// Returns (slot, unit, description).
    fn operand(&mut self, o: &OperandDoc, path: &str) -> Option<(Slot, Unit, String)> {
        match (&o.feature, &o.ty) {
            (Some(_), Some(_)) => {
                self.errors.push(issue(
                    path,
                    "ambiguous_operand",
                    "An operand is either a `feature` or a literal `type`, not both.",
                ));
                None
            }
            (None, None) => {
                self.errors.push(issue(
                    path,
                    "empty_operand",
                    "Operand needs `feature` or `type` + `value`.",
                ));
                None
            }
            (Some(name), None) => {
                let key = self.feature_key(name, o, path)?;
                let idx = self.feature_index(key);
                Some((
                    Slot::Feature { index: idx },
                    key.unit(),
                    describe::feature_label(&key),
                ))
            }
            (None, Some(ty)) => {
                if o.window_ms.is_some()
                    || o.interval_ms.is_some()
                    || o.period.is_some()
                    || o.fast.is_some()
                    || o.slow.is_some()
                    || o.signal.is_some()
                    || o.std_dev_x100.is_some()
                {
                    self.errors.push(issue(
                        path,
                        "invalid_fields",
                        "Literal operands accept only `type` and `value`.",
                    ));
                }
                let Some(v) = &o.value else {
                    self.errors.push(issue(
                        path,
                        "missing_value",
                        "Literal operand requires `value`.",
                    ));
                    return None;
                };
                let (unit, value) = self.literal(ty, v, path)?;
                Some((
                    Slot::Const { value },
                    unit,
                    describe::literal_label(unit, &value),
                ))
            }
        }
    }

    fn literal(&mut self, ty: &str, v: &serde_json::Value, path: &str) -> Option<(Unit, Value)> {
        let num = v
            .as_f64()
            .or_else(|| v.as_str().and_then(|s| s.trim().parse::<f64>().ok()));
        let bad = |s: &mut Self, msg: String| {
            s.errors.push(issue(path, "invalid_value", msg));
            None
        };
        match ty {
            "quote_atomic" => {
                let parsed = match v {
                    serde_json::Value::String(s) => s.trim().parse::<u128>().ok(),
                    serde_json::Value::Number(n) => n.as_u64().map(|x| x as u128),
                    _ => None,
                };
                match parsed {
                    Some(x) if x <= 1_000_000_000_000_000_000 => Some((Unit::QuoteAtomic, Value::Atomic(x))),
                    _ => bad(self, "quote_atomic must be a non-negative integer string of atomic units (≤ 1e18).".into()),
                }
            }
            "count" => match num {
                Some(x) if x >= 0.0 && x.fract() == 0.0 && x <= 1e9 => {
                    Some((Unit::Count, Value::Num(x)))
                }
                _ => bad(
                    self,
                    "count must be a whole number between 0 and 1,000,000,000.".into(),
                ),
            },
            "bps" => match num {
                Some(x) if x.is_finite() && (-10_000.0..=1_000_000.0).contains(&x) => {
                    Some((Unit::Bps, Value::Num(x)))
                }
                _ => bad(
                    self,
                    "bps must be between -10000 (−100%) and 1000000.".into(),
                ),
            },
            "duration_ms" => match num {
                Some(x) if x >= 0.0 && x.fract() == 0.0 && x <= 30.0 * 86_400_000.0 => {
                    Some((Unit::DurationMs, Value::Num(x)))
                }
                _ => bad(
                    self,
                    "duration_ms must be a whole number of milliseconds up to 30 days.".into(),
                ),
            },
            "price" => match num {
                Some(x) if x.is_finite() && x >= 0.0 => Some((Unit::Price, Value::Num(x))),
                _ => bad(self, "price must be a finite non-negative number.".into()),
            },
            "index" => match num {
                Some(x) if (0.0..=100.0).contains(&x) => Some((Unit::Index, Value::Num(x))),
                _ => bad(self, "index must be between 0 and 100.".into()),
            },
            other => {
                self.errors.push(issue(path, "unknown_literal_type", format!("Unknown literal type `{other}`. Allowed: quote_atomic, count, bps, duration_ms, price, index.")));
                None
            }
        }
    }

    fn feature_key(&mut self, name: &str, o: &OperandDoc, path: &str) -> Option<FeatureKey> {
        let needs_window = matches!(
            name,
            "swap_count"
                | "volume_quote"
                | "buy_count"
                | "sell_count"
                | "buy_volume_quote"
                | "sell_volume_quote"
                | "unique_traders"
                | "return"
        );
        let indicator = matches!(
            name,
            "sma"
                | "ema"
                | "rsi"
                | "atr"
                | "macd"
                | "macd_signal"
                | "bollinger_upper"
                | "bollinger_lower"
        );
        let plain = matches!(
            name,
            "price" | "liquidity_quote" | "market_age" | "data_age"
        );
        if !needs_window && !indicator && !plain {
            self.errors.push(issue(path, "unknown_feature", format!("Unknown feature `{name}`. It is not in the feature registry, so it cannot be used.")));
            return None;
        }
        let mut ok = true;
        let mut extra = |field: &str, present: bool, s: &mut Self| {
            if present {
                s.errors.push(issue(
                    path,
                    "unexpected_param",
                    format!("`{name}` does not take `{field}`."),
                ));
                ok = false;
            }
        };
        if !needs_window {
            extra("windowMs", o.window_ms.is_some(), self);
        }
        if !indicator {
            extra("intervalMs", o.interval_ms.is_some(), self);
            extra("period", o.period.is_some(), self);
        }
        if !matches!(name, "macd" | "macd_signal") {
            extra("fast", o.fast.is_some(), self);
            extra("slow", o.slow.is_some(), self);
        }
        if name != "macd_signal" {
            extra("signal", o.signal.is_some(), self);
        }
        if !name.starts_with("bollinger") {
            extra("stdDevX100", o.std_dev_x100.is_some(), self);
        }
        if matches!(name, "macd" | "macd_signal") {
            extra("period", o.period.is_some(), self);
        }
        if !ok {
            return None;
        }
        if plain {
            return Some(match name {
                "price" => FeatureKey::Price,
                "liquidity_quote" => FeatureKey::LiquidityQuote,
                "market_age" => FeatureKey::MarketAge,
                _ => FeatureKey::DataAge,
            });
        }
        if needs_window {
            let Some(w) = o.window_ms else {
                self.errors.push(issue(
                    path,
                    "missing_param",
                    format!("`{name}` requires `windowMs`."),
                ));
                return None;
            };
            if !(MIN_WINDOW_MS..=MAX_WINDOW_MS).contains(&w) || w % 1000 != 0 {
                self.errors.push(issue(
                    path,
                    "invalid_window",
                    "windowMs must be whole seconds between 1 s and 24 h.",
                ));
                return None;
            }
            return Some(match name {
                "swap_count" => FeatureKey::SwapCount { window_ms: w },
                "volume_quote" => FeatureKey::VolumeQuote { window_ms: w },
                "buy_count" => FeatureKey::BuyCount { window_ms: w },
                "sell_count" => FeatureKey::SellCount { window_ms: w },
                "buy_volume_quote" => FeatureKey::BuyVolumeQuote { window_ms: w },
                "sell_volume_quote" => FeatureKey::SellVolumeQuote { window_ms: w },
                "unique_traders" => FeatureKey::UniqueTraders { window_ms: w },
                _ => FeatureKey::Return { window_ms: w },
            });
        }
        let Some(interval) = o.interval_ms else {
            self.errors.push(issue(
                path,
                "missing_param",
                format!("`{name}` requires `intervalMs` (15000, 60000 or 300000)."),
            ));
            return None;
        };
        if !ALLOWED_INTERVALS_MS.contains(&interval) {
            self.errors.push(issue(
                path,
                "invalid_interval",
                "intervalMs must be 15000, 60000 or 300000.",
            ));
            return None;
        }
        let period_ok = |p: u32| (2..=200).contains(&p);
        match name {
            "macd" | "macd_signal" => {
                let fast = o.fast.unwrap_or(12);
                let slow = o.slow.unwrap_or(26);
                let signal = o.signal.unwrap_or(9);
                if !period_ok(fast) || !period_ok(slow) || !period_ok(signal) || fast >= slow {
                    self.errors.push(issue(
                        path,
                        "invalid_period",
                        "MACD needs 2 ≤ fast < slow ≤ 200 and 2 ≤ signal ≤ 200.",
                    ));
                    return None;
                }
                Some(if name == "macd" {
                    FeatureKey::Macd {
                        interval_ms: interval,
                        fast,
                        slow,
                    }
                } else {
                    FeatureKey::MacdSignal {
                        interval_ms: interval,
                        fast,
                        slow,
                        signal,
                    }
                })
            }
            _ => {
                let Some(period) = o.period else {
                    self.errors.push(issue(
                        path,
                        "missing_param",
                        format!("`{name}` requires `period`."),
                    ));
                    return None;
                };
                if !period_ok(period) {
                    self.errors.push(issue(
                        path,
                        "invalid_period",
                        "period must be between 2 and 200.",
                    ));
                    return None;
                }
                Some(match name {
                    "sma" => FeatureKey::Sma {
                        interval_ms: interval,
                        period,
                    },
                    "ema" => FeatureKey::Ema {
                        interval_ms: interval,
                        period,
                    },
                    "rsi" => FeatureKey::Rsi {
                        interval_ms: interval,
                        period,
                    },
                    "atr" => FeatureKey::Atr {
                        interval_ms: interval,
                        period,
                    },
                    _ => {
                        let k = o.std_dev_x100.unwrap_or(200);
                        if !(50..=500).contains(&k) {
                            self.errors.push(issue(
                                path,
                                "invalid_param",
                                "stdDevX100 must be between 50 and 500.",
                            ));
                            return None;
                        }
                        if name == "bollinger_upper" {
                            FeatureKey::BollingerUpper {
                                interval_ms: interval,
                                period,
                                std_dev_x100: k,
                            }
                        } else {
                            FeatureKey::BollingerLower {
                                interval_ms: interval,
                                period,
                                std_dev_x100: k,
                            }
                        }
                    }
                })
            }
        }
    }
}

/// Validate and compile a strategy document.
pub fn compile(doc: &StrategyDoc, ctx: &CompileContext) -> Result<Compiled, Vec<Issue>> {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let mut doc = doc.clone();

    // Header ---------------------------------------------------------------
    if doc.schema_version != SCHEMA_VERSION {
        errors.push(issue(
            "schemaVersion",
            "unsupported_schema",
            format!("Only schemaVersion {SCHEMA_VERSION} is supported."),
        ));
    }
    doc.name = doc.name.trim().to_string();
    if doc.name.is_empty() || doc.name.chars().count() > 80 {
        errors.push(issue(
            "name",
            "invalid_name",
            "Name must be 1–80 characters.",
        ));
    }
    if let Some(d) = &doc.description {
        if d.chars().count() > 2000 {
            errors.push(issue(
                "description",
                "too_long",
                "Description must be at most 2000 characters.",
            ));
        }
    }

    // Universe -------------------------------------------------------------
    if doc.universe.venues.is_empty() {
        errors.push(issue(
            "universe.venues",
            "empty",
            "Select at least one venue.",
        ));
    }
    doc.universe.venues.sort();
    doc.universe.venues.dedup();
    for v in &doc.universe.venues {
        if !ctx.venues.contains(v) {
            errors.push(issue(
                "universe.venues",
                "unknown_venue",
                format!("Venue `{v}` is not registered."),
            ));
        }
    }
    doc.universe.quote_assets.sort();
    doc.universe.quote_assets.dedup();
    if doc.universe.quote_assets.is_empty() {
        errors.push(issue(
            "universe.quoteAssets",
            "empty",
            "Select at least one quote asset.",
        ));
    }
    for q in &doc.universe.quote_assets {
        if !ctx.quote_assets.contains(q) {
            errors.push(issue(
                "universe.quoteAssets",
                "unsupported_quote",
                format!("Quote asset `{q}` is not supported."),
            ));
        }
    }
    if let (Some(a), Some(b)) = (
        doc.universe.min_instrument_age_ms,
        doc.universe.max_instrument_age_ms,
    ) {
        if a >= b {
            errors.push(issue(
                "universe",
                "contradiction",
                "Minimum instrument age must be below the maximum age.",
            ));
        }
    }
    doc.universe.instruments.sort();
    doc.universe.instruments.dedup();
    if doc.universe.instruments.len() > 500 {
        errors.push(issue(
            "universe.instruments",
            "too_many",
            "At most 500 allowlisted instruments.",
        ));
    }

    // Trigger ----------------------------------------------------------------
    if doc.trigger.kind != "market_event" {
        errors.push(issue(
            "trigger.kind",
            "unsupported_trigger",
            "Only `market_event` triggers are supported.",
        ));
    }
    doc.trigger.event_kinds.sort();
    doc.trigger.event_kinds.dedup();
    if doc.trigger.event_kinds.is_empty() {
        errors.push(issue(
            "trigger.eventKinds",
            "empty",
            "Select at least one event kind.",
        ));
    }
    for k in &doc.trigger.event_kinds {
        if k != "swap" && k != "liquidity_change" {
            errors.push(issue(
                "trigger.eventKinds",
                "unsupported_event",
                format!("Event kind `{k}` cannot trigger evaluation."),
            ));
        }
    }

    // Expressions -------------------------------------------------------------
    let mut features = Vec::new();
    let mut rules = Vec::new();
    let mut cross_slots = 0u16;
    let mut total_nodes = 0usize;
    let mut depth = 0;
    let entry_plan = {
        let mut b = Builder {
            features: &mut features,
            rules: &mut rules,
            errors: &mut errors,
            cross_slots: &mut cross_slots,
            nodes: vec![],
            max_depth: 0,
            total_nodes: &mut total_nodes,
            group: "entry",
        };
        let root = b.build(&doc.entry, "entry", 1);
        depth = depth.max(b.max_depth);
        root.map(|r| Plan {
            nodes: b.nodes,
            root: r,
        })
    };
    let exit_plan = match &doc.exits.exit_when {
        Some(e) => {
            let mut b = Builder {
                features: &mut features,
                rules: &mut rules,
                errors: &mut errors,
                cross_slots: &mut cross_slots,
                nodes: vec![],
                max_depth: 0,
                total_nodes: &mut total_nodes,
                group: "exit",
            };
            let root = b.build(e, "exits.exitWhen", 1);
            depth = depth.max(b.max_depth);
            root.map(|r| Plan {
                nodes: b.nodes,
                root: r,
            })
        }
        None => None,
    };
    if features.len() > MAX_FEATURES {
        errors.push(issue(
            "entry",
            "too_many_features",
            format!("At most {MAX_FEATURES} distinct features per strategy."),
        ));
    }

    // Sizing -----------------------------------------------------------------
    let max_order = doc.limits.max_order_quote_atomic;
    match &doc.sizing {
        Sizing::FixedQuote { amount_atomic } => {
            if *amount_atomic == 0 {
                errors.push(issue(
                    "sizing.amountAtomic",
                    "invalid_value",
                    "Order size must be greater than zero.",
                ));
            }
            if *amount_atomic > max_order {
                errors.push(issue(
                    "sizing.amountAtomic",
                    "contradiction",
                    "Order size exceeds limits.maxOrderQuoteAtomic.",
                ));
            }
        }
        Sizing::BudgetBps { bps, max_atomic } => {
            if *bps == 0 || *bps > 10_000 {
                errors.push(issue(
                    "sizing.bps",
                    "invalid_value",
                    "Budget share must be 1–10000 bps.",
                ));
            }
            if *max_atomic == 0 || *max_atomic > max_order {
                errors.push(issue(
                    "sizing.maxAtomic",
                    "contradiction",
                    "Sizing cap must be positive and ≤ limits.maxOrderQuoteAtomic.",
                ));
            }
        }
    }

    // Exits --------------------------------------------------------------------
    let ex = &doc.exits;
    if ex.stop_loss_bps.is_none()
        && ex.take_profit_bps.is_none()
        && ex.trailing_stop_bps.is_none()
        && ex.max_hold_ms.is_none()
        && ex.exit_when.is_none()
    {
        errors.push(issue("exits", "no_exit", "Define at least one exit: stop loss, take profit, trailing stop, max hold or an exit rule."));
    }
    if let Some(v) = ex.stop_loss_bps {
        if v == 0 || v >= 10_000 {
            errors.push(issue(
                "exits.stopLossBps",
                "invalid_value",
                "Stop loss must be between 1 and 9999 bps.",
            ));
        }
    } else {
        warnings.push(issue("exits.stopLossBps", "no_stop_loss", "No stop loss: losses on a position are only limited by other exits and account risk limits."));
    }
    if let Some(v) = ex.take_profit_bps {
        if v == 0 || v > 1_000_000 {
            errors.push(issue(
                "exits.takeProfitBps",
                "invalid_value",
                "Take profit must be between 1 and 1000000 bps.",
            ));
        }
    }
    if let Some(v) = ex.trailing_stop_bps {
        if v == 0 || v >= 10_000 {
            errors.push(issue(
                "exits.trailingStopBps",
                "invalid_value",
                "Trailing stop must be between 1 and 9999 bps.",
            ));
        }
    }
    if let Some(v) = ex.max_hold_ms {
        if !(1_000..=7 * 86_400_000).contains(&v) {
            errors.push(issue(
                "exits.maxHoldMs",
                "invalid_value",
                "Max hold must be between 1 s and 7 days.",
            ));
        }
    }
    if let (Some(sl), Some(tp)) = (ex.stop_loss_bps, ex.take_profit_bps) {
        if tp < sl / 4 {
            warnings.push(issue(
                "exits",
                "asymmetric_exits",
                "Take profit is much tighter than the stop loss; costs may dominate small targets.",
            ));
        }
    }

    // Limits ---------------------------------------------------------------------
    let l = &doc.limits;
    if l.max_open_positions == 0 || l.max_open_positions > 50 {
        errors.push(issue(
            "limits.maxOpenPositions",
            "invalid_value",
            "Max open positions must be 1–50.",
        ));
    }
    if max_order == 0 {
        errors.push(issue(
            "limits.maxOrderQuoteAtomic",
            "invalid_value",
            "Max order size must be greater than zero.",
        ));
    }
    if l.max_slippage_bps == 0 || l.max_slippage_bps > 5_000 {
        errors.push(issue(
            "limits.maxSlippageBps",
            "invalid_value",
            "Max slippage must be 1–5000 bps.",
        ));
    }
    if l.max_data_age_ms < 100 || l.max_data_age_ms > 600_000 {
        errors.push(issue(
            "limits.maxDataAgeMs",
            "invalid_value",
            "Max data age must be between 100 ms and 10 minutes.",
        ));
    }
    if l.cooldown_ms > 86_400_000 {
        errors.push(issue(
            "limits.cooldownMs",
            "invalid_value",
            "Cooldown must be at most 24 h.",
        ));
    }
    if l.max_slippage_bps > 1_000 {
        warnings.push(issue(
            "limits.maxSlippageBps",
            "wide_slippage",
            "Slippage tolerance above 10% exposes orders to large adverse fills.",
        ));
    }

    if !ctx.cost_profiles.contains(&doc.cost_profile_id) {
        errors.push(issue(
            "costProfileId",
            "unknown_cost_profile",
            format!("Cost profile `{}` does not exist.", doc.cost_profile_id),
        ));
    }

    let has_unknown_window = features
        .iter()
        .any(|f| f.window_ms().map(|w| w > 3_600_000).unwrap_or(false));
    if has_unknown_window {
        warnings.push(issue(
            "entry",
            "long_window",
            "Windows longer than 1 h need long warm-up and may leave few evaluable events.",
        ));
    }

    if !errors.is_empty() {
        return Err(errors);
    }
    let entry = entry_plan.expect("entry plan exists when there are no errors");

    let max_window = features
        .iter()
        .filter_map(|f| f.window_ms())
        .max()
        .unwrap_or(0);
    let resources = ResourceEstimate {
        nodes: total_nodes,
        depth,
        features: features.len(),
        crossover_state_slots: cross_slots as usize,
        max_window_ms: max_window,
        est_state_bytes_per_instrument: 64 * features.len() + 32 * cross_slots as usize,
    };
    let hash = sha256_prefixed(canonical_json(&doc).as_bytes());
    let policy_lines = describe::policy_lines(&doc);
    Ok(Compiled {
        doc,
        hash,
        features,
        entry,
        exit_when: exit_plan,
        rules,
        crossover_slots: cross_slots,
        warnings,
        resources,
        policy_lines,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::templates;
    use serde_json::json;

    fn base() -> serde_json::Value {
        json!({
            "schemaVersion": 1,
            "name": "Test",
            "universe": {"venues": ["fixture-pumpfun"], "quoteAssets": ["SOL"]},
            "entry": {"op": "all", "children": [
                {"op": "gte", "left": {"feature": "swap_count", "windowMs": 60000}, "right": {"type": "count", "value": 20}},
                {"op": "gte", "left": {"feature": "liquidity_quote"}, "right": {"type": "quote_atomic", "value": "100000000000"}}
            ]},
            "sizing": {"kind": "fixed_quote", "amountAtomic": "1000000000"},
            "exits": {"stopLossBps": 800, "takeProfitBps": 1500},
            "limits": {"maxOpenPositions": 1, "maxOrderQuoteAtomic": "1000000000", "maxSlippageBps": 300, "maxDataAgeMs": 5000, "cooldownMs": 30000},
            "costProfileId": "fixture-cost-v1"
        })
    }

    fn run(v: serde_json::Value) -> Result<Compiled, Vec<Issue>> {
        let doc = parse_doc(&v)?;
        compile(&doc, &CompileContext::default())
    }

    fn codes(r: Result<Compiled, Vec<Issue>>) -> Vec<String> {
        r.err().unwrap().into_iter().map(|i| i.code).collect()
    }

    #[test]
    fn compiles_valid_strategy_with_stable_hash() {
        let a = run(base()).unwrap();
        let b = run(base()).unwrap();
        assert_eq!(a.hash, b.hash);
        assert!(a.hash.starts_with("sha256:"));
        assert_eq!(a.rules.len(), 2);
        assert_eq!(a.rules[0].id, "entry.0");
        assert_eq!(a.features.len(), 2);
        assert_eq!(a.rules[1].description, "Pool liquidity ≥ 100 SOL");
    }

    #[test]
    fn hash_changes_with_semantics_and_ignores_key_order() {
        let a = run(base()).unwrap();
        let mut v = base();
        v["exits"]["stopLossBps"] = json!(900);
        let b = run(v).unwrap();
        assert_ne!(a.hash, b.hash);
        // venue order is canonicalized
        let mut v2 = base();
        v2["universe"]["venues"] = json!(["fixture-pumpfun", "fixture-meteora"]);
        let mut v3 = base();
        v3["universe"]["venues"] = json!(["fixture-meteora", "fixture-pumpfun"]);
        assert_eq!(run(v2).unwrap().hash, run(v3).unwrap().hash);
    }

    #[test]
    fn rejects_unknown_fields_ops_features_and_units() {
        let mut v = base();
        v["surprise"] = json!(1);
        assert_eq!(codes(run(v)), vec!["parse_error"]);

        let mut v = base();
        v["entry"]["op"] = json!("xor");
        assert!(codes(run(v)).contains(&"unknown_operation".to_string()));

        let mut v = base();
        v["entry"]["children"][0]["left"] = json!({"feature": "twitter_sentiment"});
        assert!(codes(run(v)).contains(&"unknown_feature".to_string()));

        let mut v = base();
        v["entry"]["children"][1]["right"] = json!({"type": "count", "value": 5});
        assert!(codes(run(v)).contains(&"unit_mismatch".to_string()));

        let mut v = base();
        v["entry"]["children"][0]["left"]["windowMs"] = json!(500);
        assert!(codes(run(v)).contains(&"invalid_window".to_string()));
    }

    #[test]
    fn rejects_contradictions_and_missing_exits() {
        let mut v = base();
        v["sizing"]["amountAtomic"] = json!("5000000000");
        assert!(codes(run(v)).contains(&"contradiction".to_string()));
        let mut v = base();
        v["exits"] = json!({});
        assert!(codes(run(v)).contains(&"no_exit".to_string()));
        let mut v = base();
        v["universe"]["venues"] = json!(["real-dex"]);
        assert!(codes(run(v)).contains(&"unknown_venue".to_string()));
    }

    #[test]
    fn rejects_resource_exhaustion() {
        let mut e = json!({"op": "gte", "left": {"feature": "price"}, "right": {"type": "price", "value": 1}});
        for _ in 0..12 {
            e = json!({"op": "not", "child": e});
        }
        let mut v = base();
        v["entry"] = e;
        assert!(codes(run(v)).contains(&"too_deep".to_string()));

        let children: Vec<_> = (0..70).map(|i| json!({"op": "gte", "left": {"feature": "price"}, "right": {"type": "price", "value": i}})).collect();
        let mut v = base();
        v["entry"] = json!({"op": "any", "children": children});
        assert!(codes(run(v)).contains(&"too_many_nodes".to_string()));
    }

    #[test]
    fn rejects_constant_expressions_and_bad_indicator_params() {
        let mut v = base();
        v["entry"] = json!({"op": "gt", "left": {"type": "count", "value": 2}, "right": {"type": "count", "value": 1}});
        assert!(codes(run(v)).contains(&"constant_expression".to_string()));
        let mut v = base();
        v["entry"] = json!({"op": "lt", "left": {"feature": "rsi", "intervalMs": 60000, "period": 1}, "right": {"type": "index", "value": 30}});
        assert!(codes(run(v)).contains(&"invalid_period".to_string()));
        let mut v = base();
        v["entry"] = json!({"op": "lt", "left": {"feature": "rsi", "intervalMs": 7000, "period": 14}, "right": {"type": "index", "value": 30}});
        assert!(codes(run(v)).contains(&"invalid_interval".to_string()));
    }

    #[test]
    fn templates_all_compile() {
        for t in templates::templates() {
            let r = compile(&t.doc, &CompileContext::default());
            assert!(r.is_ok(), "template {} failed: {:?}", t.id, r.err());
        }
    }
}
