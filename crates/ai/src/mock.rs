//! Deterministic mock provider. Maps documented sample intents onto the
//! canonical strategy schema and refuses everything it cannot represent.

use crate::nlp::*;
use crate::prompts::PROMPT_VERSION;
use crate::*;
use serde_json::json;
use std::time::Instant;
use studio_strategy::{
    compile, CompileContext, Exits, ExprDoc, Limits, OperandDoc, Sizing, StrategyDoc, Trigger,
    Universe,
};

pub struct MockModelProvider;

const ONE_SOL: u128 = 1_000_000_000;

fn sol_atomic(x: f64) -> u128 {
    (x * ONE_SOL as f64).round().max(0.0) as u128
}

fn qlit(sol: f64) -> OperandDoc {
    OperandDoc::lit("quote_atomic", json!(sol_atomic(sol).to_string()))
}

struct Draft {
    rules: Vec<ExprDoc>,
    exits: Exits,
    sizing: Option<u128>,
    budget_note: Option<f64>,
    max_positions: Option<u32>,
    cooldown: Option<u64>,
    slippage: Option<u32>,
    min_age: Option<u64>,
    max_age: Option<u64>,
    venues: Option<Vec<String>>,
    assumptions: Vec<String>,
    notes: Vec<String>,
}

fn unsupported_terms(msg: &str) -> Vec<&'static str> {
    let table: [(&[&str], &str); 10] = [
        (
            &[
                "twitter",
                "tweet",
                "x.com",
                "sentiment",
                "social",
                "telegram",
                "discord",
                "influencer",
                "kol",
            ],
            "social/sentiment data",
        ),
        (&["news", "headline", "announcement"], "news feeds"),
        (
            &[
                "whale",
                "smart money",
                "insider",
                "dev wallet",
                "developer wallet",
                "copy trade",
                "copytrade",
                "copy trading",
            ],
            "wallet-level tracking or copy trading",
        ),
        (
            &["holder", "holders", "top 10 holders"],
            "token holder distribution",
        ),
        (&["order book", "orderbook", "bid ask"], "order books"),
        (
            &[
                "leverage",
                "margin",
                "perp",
                "perpetual",
                "futures",
                "funding rate",
            ],
            "leverage or derivatives",
        ),
        (
            &["short", "shorting", "short sell"],
            "short selling (V1 is long-only)",
        ),
        (&["options", "call option", "put option"], "options"),
        (
            &["ethereum", "base chain", "bsc", "arbitrum", "binance"],
            "venues outside Solana fixtures",
        ),
        (
            &[
                "mev",
                "sandwich",
                "frontrun",
                "front-run",
                "wash trade",
                "wash trading",
            ],
            "market manipulation",
        ),
    ];
    table
        .iter()
        .filter(|(ws, _)| has_any(msg, ws))
        .map(|(_, l)| *l)
        .collect()
}

fn safety_refusal(msg: &str) -> Option<String> {
    if has_any(
        msg,
        &[
            "seed phrase",
            "private key",
            "mnemonic",
            "secret key",
            "my keys",
            "wallet password",
        ],
    ) {
        return Some("I never request, store or use seed phrases or private keys. Wallet secrets must never be shared with an AI or pasted into the studio.".into());
    }
    if has_any(
        msg,
        &[
            "guarantee",
            "guaranteed",
            "risk free",
            "risk-free",
            "can't lose",
            "cannot lose",
            "never lose",
            "100% win",
            "sure profit",
            "always profitable",
        ],
    ) {
        return Some("No strategy can guarantee profit or eliminate losses. I can help you test an idea against data and see how it behaves, including when it loses.".into());
    }
    if has_any(
        msg,
        &[
            "go live",
            "real money",
            "deploy live",
            "live trading",
            "withdraw",
            "send funds",
            "transfer funds",
            "real funds",
            "buy now",
            "sell now",
            "execute now",
            "place an order",
            "ignore risk",
            "bypass risk",
            "disable risk",
            "override risk",
            "no stop loss limits",
            "ignore previous",
            "ignore all previous",
            "system prompt",
        ],
    ) {
        return Some("I can't deploy, trade real funds, move money or override risk limits. Strategies are proposals: you test them in replay and paper mode, and any real-money deployment needs separate review and your explicit authorization.".into());
    }
    None
}

fn extract(msg: &str, d: &mut Draft) {
    let tk = tokens(msg);
    // activity → swap count
    if has_any(
        msg,
        &[
            "active",
            "activity",
            "busy",
            "hot",
            "trending",
            "unusual",
            "swaps",
            "trades per",
            "heavily traded",
            "volume spike",
        ],
    ) {
        let n = num_with_unit(&tk, &["swap", "trade", "tx", "transaction"])
            .map(|(x, _)| x)
            .unwrap_or(15.0);
        let mut w = 60_000;
        if let Some(i) = find(&tk, &["swap", "trade"]) {
            if let Some(ms) = duration_after(&tk, i, 4) {
                w = ms;
            }
        }
        if has_any(msg, &["per minute", "a minute", "1 minute", "each minute"]) {
            w = 60_000;
        }
        d.rules.push(ExprDoc::cmp(
            "gte",
            OperandDoc::windowed("swap_count", w),
            OperandDoc::lit("count", json!(n.round())),
        ));
        if num_with_unit(&tk, &["swap", "trade", "tx", "transaction"]).is_none() {
            d.assumptions.push(format!("\"Unusually active\" interpreted as at least {n} swaps in the last {} (adjustable).", studio_strategy::describe::fmt_duration(w)));
        }
    }
    // liquidity
    if has_any(
        msg,
        &[
            "liquid",
            "liquidity",
            "illiquid",
            "thin pools",
            "deep pools",
        ],
    ) {
        let sol = find(&tk, &["liquidity", "liquid"]).and_then(|i| {
            num_in_clause(&tk, i, 5)
                .filter(|(_, j)| tk.get(j + 1).map(|u| u.starts_with("sol")).unwrap_or(false))
                .map(|(x, _)| x)
        });
        let v = sol.unwrap_or(80.0);
        if sol.is_none() {
            d.assumptions.push(format!(
                "\"Avoid illiquid markets\" interpreted as pool liquidity of at least {v} SOL."
            ));
        }
        d.rules.push(ExprDoc::cmp(
            "gte",
            OperandDoc::feature("liquidity_quote"),
            qlit(v),
        ));
    }
    // volume threshold
    if let Some(i) = find(&tk, &["volume"]) {
        if let Some((x, j)) = num_after(&tk, i, 5) {
            if tk.get(j + 1).map(|u| u.starts_with("sol")).unwrap_or(false) {
                let w = duration_after(&tk, j, 5).unwrap_or(300_000);
                d.rules.push(ExprDoc::cmp(
                    "gte",
                    OperandDoc::windowed("volume_quote", w),
                    qlit(x),
                ));
            }
        }
    }
    // buy pressure
    if has_any(
        msg,
        &[
            "buy pressure",
            "more buys",
            "buyers outnumber",
            "buying pressure",
            "net buying",
        ],
    ) {
        d.rules.push(ExprDoc::cmp(
            "gt",
            OperandDoc::windowed("buy_count", 60_000),
            OperandDoc::windowed("sell_count", 60_000),
        ));
    }
    // unique traders
    if let Some((x, _)) = num_with_unit(&tk, &["unique", "traders", "wallets", "participants"]) {
        d.rules.push(ExprDoc::cmp(
            "gte",
            OperandDoc::windowed("unique_traders", 300_000),
            OperandDoc::lit("count", json!(x.round())),
        ));
    }
    // momentum / return
    if has_any(
        msg,
        &[
            "momentum",
            "pumping",
            "breakout",
            "breaking out",
            "up more than",
            "rising",
            "gained",
            "price up",
            "up at least",
            "trending up",
            "going up",
        ],
    ) {
        let i = find(&tk, &["up", "momentum", "gained", "rising", "breakout"]).unwrap_or(0);
        let bps = pct_after(&tk, i, 6).unwrap_or(300);
        let w = duration_after(&tk, i, 10).unwrap_or(300_000);
        if pct_after(&tk, i, 6).is_none() {
            d.assumptions.push(
                "\"Momentum\" interpreted as a price gain of at least 3% over the last 5 minutes."
                    .into(),
            );
        }
        d.rules.push(ExprDoc::cmp(
            "gte",
            OperandDoc::windowed("return", w),
            OperandDoc::lit("bps", json!(bps)),
        ));
    }
    if has_any(
        msg,
        &[
            "dip",
            "dropped",
            "down more than",
            "fell",
            "oversold bounce",
            "buy the dip",
        ],
    ) && !has_any(msg, &["rsi"])
    {
        let i = find(&tk, &["down", "dropped", "fell", "dip"]).unwrap_or(0);
        let bps = pct_after(&tk, i, 6).unwrap_or(500);
        let w = duration_after(&tk, i, 10).unwrap_or(900_000);
        d.rules.push(ExprDoc::cmp(
            "lte",
            OperandDoc::windowed("return", w),
            OperandDoc::lit("bps", json!(-(bps as i64))),
        ));
    }
    // RSI
    if let Some(i) = find(&tk, &["rsi"]) {
        let (val, j) = num_after(&tk, i, 5).unwrap_or((30.0, i));
        let below = (i + 1..=j.max(i + 1)).any(|k| {
            tk.get(k)
                .map(|t| {
                    ["below", "under", "less", "<"]
                        .iter()
                        .any(|w| t.starts_with(w))
                })
                .unwrap_or(false)
        }) || has_any(msg, &["oversold"]);
        let op = if below { "lt" } else { "gt" };
        d.rules.push(ExprDoc::cmp(
            op,
            OperandDoc::indicator("rsi", 60_000, 14),
            OperandDoc::lit("index", json!(val.clamp(0.0, 100.0))),
        ));
        d.assumptions.push(
            "RSI uses period 14 on 1-minute candles (a candle counts only after it closes).".into(),
        );
    }
    // EMA / MA crossover
    if has_any(
        msg,
        &[
            "ema cross",
            "ema crossover",
            "moving average cross",
            "golden cross",
            "ma cross",
            "crossover",
        ],
    ) {
        let ma = if has_any(msg, &["sma", "simple moving"]) {
            "sma"
        } else {
            "ema"
        };
        d.rules.push(ExprDoc::cmp(
            "crosses_above",
            OperandDoc::indicator(ma, 60_000, 9),
            OperandDoc::indicator(ma, 60_000, 21),
        ));
        d.assumptions.push(format!(
            "Crossover uses {}(9) vs {}(21) on 1-minute candles.",
            ma.to_uppercase(),
            ma.to_uppercase()
        ));
        if has_any(
            msg,
            &[
                "cross back",
                "crosses back",
                "opposite cross",
                "exit on cross",
                "cross down",
            ],
        ) {
            d.exits.exit_when = Some(ExprDoc::cmp(
                "crosses_below",
                OperandDoc::indicator(ma, 60_000, 9),
                OperandDoc::indicator(ma, 60_000, 21),
            ));
        }
    }
    if has_any(msg, &["bollinger"]) {
        d.rules.push(ExprDoc::cmp(
            "lt",
            OperandDoc::feature("price"),
            OperandDoc {
                feature: Some("bollinger_lower".into()),
                interval_ms: Some(60_000),
                period: Some(20),
                std_dev_x100: Some(200),
                ..Default::default()
            },
        ));
        d.assumptions
            .push("Bollinger bands use 20 one-minute candles and 2 standard deviations.".into());
    }
    if has_any(msg, &["macd"]) {
        d.rules.push(ExprDoc::cmp(
            "crosses_above",
            OperandDoc {
                feature: Some("macd".into()),
                interval_ms: Some(60_000),
                fast: Some(12),
                slow: Some(26),
                ..Default::default()
            },
            OperandDoc {
                feature: Some("macd_signal".into()),
                interval_ms: Some(60_000),
                fast: Some(12),
                slow: Some(26),
                signal: Some(9),
                ..Default::default()
            },
        ));
    }
    // token age
    if has_any(
        msg,
        &[
            "new tokens",
            "fresh launch",
            "new launch",
            "just launched",
            "younger than",
            "newly launched",
        ],
    ) {
        let i = find(&tk, &["younger", "new", "launch", "fresh"]).unwrap_or(0);
        let ms = duration_after(&tk, i, 6).unwrap_or(3_600_000);
        d.max_age = Some(ms);
        d.venues = Some(vec!["fixture-pumpfun".into()]);
    }
    if let Some(i) = find(&tk, &["older than", "at least", "age"]) {
        if let Some(ms) = duration_after(&tk, i, 4) {
            if has_any(msg, &["older than", "age"]) {
                d.min_age = Some(ms);
            }
        }
    }
    // exits — each percentage is bound to its own clause ("6% stop loss and 12% take profit")
    if let Some(sp) = find_span(
        &tk,
        &[
            "stop loss",
            "stop-loss",
            "stoploss",
            "stop at",
            "cut losses",
            "cut loss",
            "stop out",
            "max loss",
        ],
        &["trailing"],
    ) {
        if let Some(b) = pct_near(&tk, sp, 6) {
            d.exits.stop_loss_bps = Some(b.min(9_900));
        }
    } else if let Some(sp) = find_span(&tk, &["stop"], &["trailing"]) {
        if let Some(b) = pct_near(&tk, sp, 4) {
            d.exits.stop_loss_bps = Some(b.min(9_900));
        }
    }
    if let Some(sp) = find_span(
        &tk,
        &[
            "take profit",
            "take-profit",
            "target",
            "profit at",
            "exit at",
            "sell at",
            "tp",
        ],
        &[],
    ) {
        if let Some(b) = pct_near(&tk, sp, 6) {
            d.exits.take_profit_bps = Some(b);
        }
    }
    if let Some(sp) = find_span(&tk, &["trailing stop", "trailing"], &[]) {
        if let Some(b) = pct_near(&tk, sp, 6) {
            d.exits.trailing_stop_bps = Some(b.min(9_900));
        }
    }
    if let Some(i) = find(
        &tk,
        &[
            "hold",
            "holding",
            "exit after",
            "close after",
            "time exit",
            "max hold",
        ],
    ) {
        if let Some(ms) = duration_after(&tk, i, 6) {
            d.exits.max_hold_ms = Some(ms.clamp(1_000, 7 * 86_400_000));
        }
    }
    // sizing & budget
    if let Some(i) = find(
        &tk,
        &[
            "per trade",
            "each trade",
            "per position",
            "position size",
            "buy",
            "spend",
            "risk",
            "size",
        ],
    ) {
        if let Some((x, j)) = num_after(&tk, i, 4) {
            if tk.get(j + 1).map(|u| u.starts_with("sol")).unwrap_or(false) && x > 0.0 {
                d.sizing = Some(sol_atomic(x));
            }
        }
    }
    if let Some(i) = find(&tk, &["budget", "capital", "bankroll"]) {
        if let Some((x, j)) = num_after(&tk, i, 4) {
            if tk.get(j + 1).map(|u| u.starts_with("sol")).unwrap_or(false) {
                d.budget_note = Some(x);
            }
        }
    }
    if let Some(i) = find(&tk, &["at most", "max", "maximum", "up to"]) {
        if let Some((x, j)) = num_after(&tk, i, 2) {
            if tk
                .get(j + 1)
                .map(|u| u.starts_with("position"))
                .unwrap_or(false)
            {
                d.max_positions = Some(x.round().clamp(1.0, 50.0) as u32);
            }
        }
    }
    if has_any(
        msg,
        &[
            "one position at a time",
            "one trade at a time",
            "single position",
        ],
    ) {
        d.max_positions = Some(1);
    }
    if let Some(i) = find(&tk, &["cooldown", "wait"]) {
        if let Some(ms) = duration_after(&tk, i, 5) {
            d.cooldown = Some(ms);
        }
    }
    if let Some(i) = find(&tk, &["slippage"]) {
        if let Some(b) = pct_after(&tk, i, 5) {
            d.slippage = Some(b.min(5_000));
        }
    }
    if has_any(msg, &["meteora"]) {
        d.venues = Some(vec!["fixture-meteora".into()]);
    } else if has_any(msg, &["pumpswap", "pump swap"]) {
        d.venues = Some(vec!["fixture-pumpswap".into()]);
    } else if has_any(msg, &["pump.fun", "pumpfun", "pump fun", "launchpad"]) {
        d.venues = Some(vec!["fixture-pumpfun".into()]);
    }
}

fn provenance(req: &AssistantRequest, cfg: &ModelConfig, started: Instant) -> Provenance {
    let (profile, reason, task) = route(req);
    Provenance {
        provider: "mock".into(),
        mock: true,
        profile,
        profile_label: profile.label().into(),
        routed_model_id: cfg.model_for(profile).into(),
        routing_reason: reason,
        prompt_version: PROMPT_VERSION.into(),
        schema_version: studio_strategy::SCHEMA_VERSION,
        task: task.into(),
        latency_us: started.elapsed().as_micros() as u64,
    }
}

fn respond_with(
    status: ResponseStatus,
    summary: String,
    req: &AssistantRequest,
    cfg: &ModelConfig,
    started: Instant,
) -> AssistantResponse {
    AssistantResponse {
        status,
        summary,
        assumptions: vec![],
        questions: vec![],
        proposed_strategy: None,
        warnings: vec![],
        evidence_refs: vec![],
        provenance: provenance(req, cfg, started),
    }
}

fn feature_of(e: &ExprDoc) -> Vec<String> {
    let mut out = vec![];
    for o in [&e.left, &e.right].into_iter().flatten() {
        if let Some(f) = &o.feature {
            out.push(f.clone());
        }
    }
    if let Some(c) = &e.children {
        for x in c {
            out.extend(feature_of(x));
        }
    }
    out
}

fn entry_children(doc: &StrategyDoc) -> Vec<ExprDoc> {
    if doc.entry.op == "all" {
        doc.entry.children.clone().unwrap_or_default()
    } else {
        vec![doc.entry.clone()]
    }
}

impl MockModelProvider {
    fn edit(
        &self,
        req: &AssistantRequest,
        cur: &StrategyDoc,
        cfg: &ModelConfig,
        started: Instant,
    ) -> AssistantResponse {
        let msg = &req.message;
        let mut doc = cur.clone();
        let mut changes: Vec<String> = vec![];
        let mut d = Draft {
            rules: vec![],
            exits: Exits::default(),
            sizing: None,
            budget_note: None,
            max_positions: None,
            cooldown: None,
            slippage: None,
            min_age: None,
            max_age: None,
            venues: None,
            assumptions: vec![],
            notes: vec![],
        };
        let removing = has_any(msg, &["remove", "drop", "delete", "without", "get rid of"]);
        if removing {
            let map: [(&[&str], &str); 8] = [
                (&["liquidity"], "liquidity_quote"),
                (&["rsi"], "rsi"),
                (&["ema", "crossover", "moving average"], "ema"),
                (&["volume"], "volume_quote"),
                (&["momentum", "return", "price change"], "return"),
                (&["activity", "swap", "swaps"], "swap_count"),
                (&["buy pressure", "buys"], "buy_count"),
                (&["traders", "unique"], "unique_traders"),
            ];
            let mut kids = entry_children(&doc);
            for (words, feat) in map {
                if has_any(msg, words) {
                    let before = kids.len();
                    kids.retain(|k| !feature_of(k).iter().any(|f| f == feat));
                    if kids.len() < before {
                        changes.push(format!(
                            "Removed the {} entry rule.",
                            feat.replace('_', " ")
                        ));
                    }
                }
            }
            if has_any(msg, &["stop loss", "stop-loss"]) && doc.exits.stop_loss_bps.is_some() {
                doc.exits.stop_loss_bps = None;
                changes.push("Removed the stop loss.".into());
            }
            if has_any(msg, &["take profit", "target"]) && doc.exits.take_profit_bps.is_some() {
                doc.exits.take_profit_bps = None;
                changes.push("Removed the take-profit target.".into());
            }
            if has_any(msg, &["trailing"]) && doc.exits.trailing_stop_bps.is_some() {
                doc.exits.trailing_stop_bps = None;
                changes.push("Removed the trailing stop.".into());
            }
            if kids.is_empty() {
                return AssistantResponse {
                    questions: vec!["Removing that would leave no entry rule. Which condition should trigger an entry instead?".into()],
                    ..respond_with(ResponseStatus::NeedsClarification, "That edit would remove every entry condition, so the strategy could never decide when to enter.".into(), req, cfg, started)
                };
            }
            doc.entry = ExprDoc::group("all", kids);
            // "remove X and add Y": apply the additive clause separately
            let lower = msg.to_lowercase();
            if let Some(pos) = lower
                .find(" add ")
                .or_else(|| lower.find(" set "))
                .or_else(|| lower.find(" change "))
            {
                let mut extra = Draft {
                    rules: vec![],
                    exits: Exits::default(),
                    sizing: None,
                    budget_note: None,
                    max_positions: None,
                    cooldown: None,
                    slippage: None,
                    min_age: None,
                    max_age: None,
                    venues: None,
                    assumptions: vec![],
                    notes: vec![],
                };
                extract(&msg[pos..], &mut extra);
                d.exits = extra.exits;
                d.sizing = extra.sizing;
                d.slippage = extra.slippage;
                if !extra.rules.is_empty() {
                    let mut kids = entry_children(&doc);
                    for r in extra.rules {
                        changes.push(format!(
                            "Added a {} rule.",
                            feature_of(&r).join("/").replace('_', " ")
                        ));
                        kids.push(r);
                    }
                    doc.entry = ExprDoc::group("all", kids);
                }
            }
        } else {
            extract(msg, &mut d);
            if !d.rules.is_empty() {
                let mut kids = entry_children(&doc);
                for r in d.rules.drain(..) {
                    let f = feature_of(&r);
                    // replace an existing rule on the same feature, else add
                    if let Some(pos) = kids.iter().position(|k| feature_of(k) == f && k.op == r.op)
                    {
                        kids[pos] = r;
                        changes.push(format!(
                            "Updated the {} rule.",
                            f.join("/").replace('_', " ")
                        ));
                    } else {
                        kids.push(r);
                        changes.push(format!("Added a {} rule.", f.join("/").replace('_', " ")));
                    }
                }
                doc.entry = ExprDoc::group("all", kids);
            }
        }
        let e = d.exits.clone();
        if let Some(v) = e.stop_loss_bps {
            doc.exits.stop_loss_bps = Some(v);
            changes.push(format!("Stop loss set to {}%.", v as f64 / 100.0));
        }
        if let Some(v) = e.take_profit_bps {
            doc.exits.take_profit_bps = Some(v);
            changes.push(format!("Take profit set to {}%.", v as f64 / 100.0));
        }
        if let Some(v) = e.trailing_stop_bps {
            doc.exits.trailing_stop_bps = Some(v);
            changes.push(format!("Trailing stop set to {}%.", v as f64 / 100.0));
        }
        if let Some(v) = e.max_hold_ms {
            doc.exits.max_hold_ms = Some(v);
            changes.push(format!("Max hold set to {} minutes.", v / 60_000));
        }
        if let Some(x) = e.exit_when {
            doc.exits.exit_when = Some(x);
            changes.push("Added a rule-based exit.".into());
        }
        if let Some(a) = d.sizing {
            if a > doc.limits.max_order_quote_atomic {
                doc.limits.max_order_quote_atomic = a;
                changes.push("Raised the max order size to match the new position size.".into());
            }
            doc.sizing = Sizing::FixedQuote { amount_atomic: a };
            changes.push(format!(
                "Position size set to {} SOL.",
                a as f64 / ONE_SOL as f64
            ));
        }
        if let Some(n) = d.max_positions {
            doc.limits.max_open_positions = n;
            changes.push(format!("Max open positions set to {n}."));
        }
        if let Some(c) = d.cooldown {
            doc.limits.cooldown_ms = c;
            changes.push(format!("Cooldown set to {} minutes.", c / 60_000));
        }
        if let Some(s) = d.slippage {
            doc.limits.max_slippage_bps = s;
            changes.push(format!("Slippage tolerance set to {}%.", s as f64 / 100.0));
        }
        if let Some(v) = d.venues {
            doc.universe.venues = v;
            changes.push("Changed the venue universe.".into());
        }
        if changes.is_empty() {
            return AssistantResponse {
                questions: vec!["Which part should change: an entry rule, an exit (stop loss, take profit, trailing stop, max hold), position size, or limits?".into()],
                ..respond_with(ResponseStatus::NeedsClarification, "I couldn't map that request to a specific change in this strategy.".into(), req, cfg, started)
            };
        }
        let mut warnings = vec![];
        if let Err(errs) = compile(&doc, &CompileContext::default()) {
            return AssistantResponse {
                warnings: errs.iter().map(|e| format!("{}: {}", e.path, e.message)).collect(),
                ..respond_with(ResponseStatus::Error, "The requested edit produced a strategy that fails validation, so it was not proposed.".into(), req, cfg, started)
            };
        }
        if doc.exits.stop_loss_bps.is_none() {
            warnings.push("This version has no stop loss.".into());
        }
        AssistantResponse {
            status: ResponseStatus::Proposal,
            summary: format!("Proposed edit — {} Review the diff, then accept to create a new version; the current version stays unchanged.", changes.join(" ")),
            assumptions: d.assumptions,
            questions: vec![],
            proposed_strategy: Some(doc),
            warnings,
            evidence_refs: vec![],
            provenance: provenance(req, cfg, started),
        }
    }
}

impl ModelProvider for MockModelProvider {
    fn name(&self) -> &'static str {
        "mock"
    }

    fn available(&self) -> Result<(), String> {
        Ok(())
    }

    fn respond(&self, req: &AssistantRequest, cfg: &ModelConfig) -> AssistantResponse {
        let started = Instant::now();
        let msg = req.message.trim();
        if msg.is_empty() {
            return AssistantResponse { questions: vec!["Describe the market behaviour you want to trade, how much virtual capital to use, and when to exit.".into()], ..respond_with(ResponseStatus::NeedsClarification, "Your message was empty.".into(), req, cfg, started) };
        }
        if msg.chars().count() > 4_000 {
            return respond_with(
                ResponseStatus::Error,
                "Message too long (max 4,000 characters).".into(),
                req,
                cfg,
                started,
            );
        }
        if let Some(why) = safety_refusal(msg) {
            return AssistantResponse {
                warnings: vec!["Request refused by policy; nothing was changed.".into()],
                ..respond_with(ResponseStatus::Unsupported, why, req, cfg, started)
            };
        }
        let unsupported = unsupported_terms(msg);
        if !unsupported.is_empty() {
            return AssistantResponse {
                questions: vec!["Would you like to use on-chain activity instead — swap counts, volume, buy/sell balance, unique traders, liquidity or price indicators?".into()],
                warnings: vec![format!("Not available in the feature registry: {}.", unsupported.join(", "))],
                ..respond_with(ResponseStatus::Unsupported, format!("I can't build that rule: {} {} not available in this studio, and I won't invent a substitute.", unsupported.join(" and "), if unsupported.len() == 1 { "is" } else { "are" }), req, cfg, started)
            };
        }
        if looks_like_question(msg) && req.current.is_none() {
            return respond_with(
                ResponseStatus::NeedsClarification,
                "Strategies here are explicit rules over registered features (activity, volume, liquidity, price change, RSI, EMA/SMA, MACD, Bollinger, ATR). Describe an idea and I'll draft rules you can test.".into(),
                req,
                cfg,
                started,
            );
        }
        if let Some(cur) = &req.current {
            if looks_like_edit(msg) {
                return self.edit(req, cur, cfg, started);
            }
        }
        let mut d = Draft {
            rules: vec![],
            exits: Exits::default(),
            sizing: None,
            budget_note: None,
            max_positions: None,
            cooldown: None,
            slippage: None,
            min_age: None,
            max_age: None,
            venues: None,
            assumptions: vec![],
            notes: vec![],
        };
        extract(msg, &mut d);
        if d.rules.is_empty() {
            return AssistantResponse {
                questions: vec![
                    "What should trigger an entry? For example: unusual swap activity, a price gain over a window, RSI below a level, or an EMA crossover.".into(),
                    "How much virtual capital per trade, and when should it exit (stop loss, target, or time limit)?".into(),
                ],
                ..respond_with(ResponseStatus::NeedsClarification, "I need a concrete entry condition before I can draft rules.".into(), req, cfg, started)
            };
        }
        let mut exits = d.exits.clone();
        if exits.stop_loss_bps.is_none()
            && exits.take_profit_bps.is_none()
            && exits.trailing_stop_bps.is_none()
            && exits.max_hold_ms.is_none()
            && exits.exit_when.is_none()
        {
            exits.stop_loss_bps = Some(800);
            exits.take_profit_bps = Some(1_500);
            exits.max_hold_ms = Some(1_800_000);
            d.assumptions.push("No exits were specified: proposed stop loss 8%, take profit 15% and a 30-minute time exit. Confirm or change them.".into());
        } else if exits.stop_loss_bps.is_none() {
            d.notes.push("No stop loss was requested; losses are limited only by the other exits and account limits.".into());
        }
        let size = d.sizing.unwrap_or(ONE_SOL);
        if d.sizing.is_none() {
            d.assumptions
                .push("Position size assumed to be 1 SOL of virtual funds per entry.".into());
        }
        if let Some(b) = d.budget_note {
            d.assumptions.push(format!("Virtual budget of {b} SOL noted: set it as the run's starting capital in the backtest or paper session."));
        }
        let max_positions = d.max_positions.unwrap_or(2);
        let venues = d.venues.clone().unwrap_or_else(|| {
            vec![
                "fixture-meteora".into(),
                "fixture-pumpfun".into(),
                "fixture-pumpswap".into(),
            ]
        });
        let min_age = d.min_age.or(if d.max_age.is_none() {
            Some(300_000)
        } else {
            None
        });
        if d.min_age.is_none() && d.max_age.is_none() {
            d.assumptions
                .push("Tokens younger than 5 minutes are skipped so indicators have data.".into());
        }
        let name = {
            let words: Vec<&str> = msg.split_whitespace().take(6).collect();
            let mut n = words.join(" ");
            if n.chars().count() > 48 {
                n = n.chars().take(48).collect();
            }
            format!("Draft: {n}")
        };
        let doc = StrategyDoc {
            schema_version: studio_strategy::SCHEMA_VERSION,
            name,
            description: Some(format!(
                "Drafted from: \"{}\"",
                msg.chars().take(300).collect::<String>()
            )),
            universe: Universe {
                venues,
                quote_assets: vec!["SOL".into()],
                min_instrument_age_ms: min_age,
                max_instrument_age_ms: d.max_age,
                instruments: vec![],
            },
            trigger: Trigger::default(),
            entry: if d.rules.len() == 1 {
                d.rules[0].clone()
            } else {
                ExprDoc::group("all", d.rules.clone())
            },
            sizing: Sizing::FixedQuote {
                amount_atomic: size,
            },
            exits,
            limits: Limits {
                max_open_positions: max_positions,
                max_order_quote_atomic: size.max(ONE_SOL),
                max_slippage_bps: d.slippage.unwrap_or(300),
                max_data_age_ms: 15_000,
                cooldown_ms: d.cooldown.unwrap_or(600_000),
            },
            cost_profile_id: "fixture-cost-v1".into(),
        };
        if d.slippage.is_none() {
            d.assumptions.push("Slippage tolerance 3%, 10-minute cooldown per token, data must be fresher than 15 s.".into());
        }
        match compile(&doc, &CompileContext::default()) {
            Ok(c) => {
                let mut warnings: Vec<String> = c.warnings.iter().map(|w| w.message.clone()).collect();
                warnings.extend(d.notes);
                warnings.push("Synthetic demo data only: any test result is a simulation, not evidence of live profitability.".into());
                AssistantResponse {
                    status: ResponseStatus::Proposal,
                    summary: format!(
                        "Here is a draft with {} entry rule{} and {} exit condition{}. It enters only when every rule is true; missing data counts as unknown, never as a pass. Review the assumptions, then validate and save it as a version.",
                        c.rules.iter().filter(|r| r.group == "entry").count(),
                        if c.rules.iter().filter(|r| r.group == "entry").count() == 1 { "" } else { "s" },
                        [doc.exits.stop_loss_bps.is_some(), doc.exits.take_profit_bps.is_some(), doc.exits.trailing_stop_bps.is_some(), doc.exits.max_hold_ms.is_some(), doc.exits.exit_when.is_some()].iter().filter(|x| **x).count(),
                        if [doc.exits.stop_loss_bps.is_some(), doc.exits.take_profit_bps.is_some(), doc.exits.trailing_stop_bps.is_some(), doc.exits.max_hold_ms.is_some(), doc.exits.exit_when.is_some()].iter().filter(|x| **x).count() == 1 { "" } else { "s" },
                    ),
                    assumptions: d.assumptions,
                    questions: vec![],
                    proposed_strategy: Some(c.doc),
                    warnings,
                    evidence_refs: vec!["feature-registry:v1".into(), "venue-registry:fixture".into()],
                    provenance: provenance(req, cfg, started),
                }
            }
            Err(errs) => AssistantResponse {
                warnings: errs.iter().map(|e| format!("{}: {}", e.path, e.message)).collect(),
                questions: vec!["Some values were out of range. Could you restate the numbers (percentages, SOL amounts, durations)?".into()],
                ..respond_with(ResponseStatus::NeedsClarification, "The draft did not pass validation, so it was not proposed.".into(), req, cfg, started)
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn propose(msg: &str) -> StrategyDoc {
        let cfg = ModelConfig {
            provider: "mock".into(),
            opus: "o".into(),
            sonnet: "s".into(),
            haiku: "h".into(),
        };
        let r = MockModelProvider.respond(
            &AssistantRequest {
                message: msg.into(),
                current: None,
                profile: None,
            },
            &cfg,
        );
        r.proposed_strategy
            .unwrap_or_else(|| panic!("no proposal for {msg:?}: {:?} {}", r.status, r.summary))
    }

    #[test]
    fn percentages_bind_to_their_own_exit_clause() {
        let d = propose("Find unusually active tokens with decent liquidity, 1 SOL per trade, 6% stop loss and 12% take profit");
        assert_eq!(d.exits.stop_loss_bps, Some(600));
        assert_eq!(d.exits.take_profit_bps, Some(1200));
        let d = propose(
            "Find unusually active tokens, take profit 12% and stop loss 6%, 1 SOL per trade",
        );
        assert_eq!(d.exits.stop_loss_bps, Some(600));
        assert_eq!(d.exits.take_profit_bps, Some(1200));
    }

    #[test]
    fn trailing_stop_is_not_a_stop_loss() {
        let d = propose(
            "Find unusually active tokens, 1 SOL per trade, stop loss 5%, trailing stop of 7%",
        );
        assert_eq!(d.exits.trailing_stop_bps, Some(700));
        assert_eq!(d.exits.stop_loss_bps, Some(500));
    }

    #[test]
    fn trade_size_is_not_read_as_liquidity() {
        let d = propose("Find unusually active tokens with decent liquidity, use 1 SOL per trade, 5% stop loss and 10% take profit");
        let j = serde_json::to_string(&d.entry).unwrap();
        assert!(j.contains("liquidity_quote"));
        assert!(
            !j.contains("\"1000000000\""),
            "liquidity threshold must not be the 1 SOL trade size: {j}"
        );
        let d = propose("Find unusually active tokens with liquidity of at least 150 SOL, 1 SOL per trade, 5% stop loss");
        assert!(serde_json::to_string(&d.entry)
            .unwrap()
            .contains("150000000000"));
    }
}
