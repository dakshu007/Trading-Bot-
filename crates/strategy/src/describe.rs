//! Deterministic plain-language descriptions of features, literals and
//! policy. Explanations are derived from the strategy, never invented.

use crate::catalog::{FeatureKey, Unit, Value};
use crate::schema::{Sizing, StrategyDoc};
use studio_domain::{format_atomic, QUOTE_DECIMALS};

pub fn fmt_duration(ms: u64) -> String {
    if ms.is_multiple_of(3_600_000) && ms >= 3_600_000 {
        format!("{}h", ms / 3_600_000)
    } else if ms.is_multiple_of(60_000) && ms >= 60_000 {
        format!("{}m", ms / 60_000)
    } else if ms.is_multiple_of(1000) {
        format!("{}s", ms / 1000)
    } else {
        format!("{ms}ms")
    }
}

pub fn fmt_bps(bps: f64) -> String {
    let pct = bps / 100.0;
    if pct.fract() == 0.0 {
        format!("{pct:.0}%")
    } else {
        format!("{pct:.2}%").trim_end_matches('0').to_string()
    }
}

pub fn fmt_quote(atomic: u128) -> String {
    format!("{} SOL", format_atomic(atomic, QUOTE_DECIMALS))
}

pub fn feature_label(k: &FeatureKey) -> String {
    use FeatureKey::*;
    let iv = |i: &u64| fmt_duration(*i);
    match k {
        Price => "Price".into(),
        LiquidityQuote => "Pool liquidity".into(),
        MarketAge => "Market age".into(),
        DataAge => "Data age".into(),
        SwapCount { window_ms } => format!("Swaps in last {}", fmt_duration(*window_ms)),
        VolumeQuote { window_ms } => format!("Volume in last {}", fmt_duration(*window_ms)),
        BuyCount { window_ms } => format!("Buys in last {}", fmt_duration(*window_ms)),
        SellCount { window_ms } => format!("Sells in last {}", fmt_duration(*window_ms)),
        BuyVolumeQuote { window_ms } => format!("Buy volume in last {}", fmt_duration(*window_ms)),
        SellVolumeQuote { window_ms } => {
            format!("Sell volume in last {}", fmt_duration(*window_ms))
        }
        UniqueTraders { window_ms } => {
            format!("Unique traders in last {}", fmt_duration(*window_ms))
        }
        Return { window_ms } => format!("Price change over {}", fmt_duration(*window_ms)),
        Sma {
            interval_ms,
            period,
        } => format!("SMA({period}) on {} candles", iv(interval_ms)),
        Ema {
            interval_ms,
            period,
        } => format!("EMA({period}) on {} candles", iv(interval_ms)),
        Rsi {
            interval_ms,
            period,
        } => format!("RSI({period}) on {} candles", iv(interval_ms)),
        Atr {
            interval_ms,
            period,
        } => format!("ATR({period}) on {} candles", iv(interval_ms)),
        Macd {
            interval_ms,
            fast,
            slow,
        } => format!("MACD({fast},{slow}) on {} candles", iv(interval_ms)),
        MacdSignal {
            interval_ms,
            fast,
            slow,
            signal,
        } => format!(
            "MACD signal({fast},{slow},{signal}) on {} candles",
            iv(interval_ms)
        ),
        BollingerUpper {
            interval_ms,
            period,
            std_dev_x100,
        } => format!(
            "Upper Bollinger({period}, {}σ) on {} candles",
            *std_dev_x100 as f64 / 100.0,
            iv(interval_ms)
        ),
        BollingerLower {
            interval_ms,
            period,
            std_dev_x100,
        } => format!(
            "Lower Bollinger({period}, {}σ) on {} candles",
            *std_dev_x100 as f64 / 100.0,
            iv(interval_ms)
        ),
    }
}

pub fn literal_label(unit: Unit, v: &Value) -> String {
    match (unit, v) {
        (Unit::QuoteAtomic, Value::Atomic(a)) => fmt_quote(*a),
        (Unit::Bps, Value::Num(b)) => fmt_bps(*b),
        (Unit::DurationMs, Value::Num(ms)) => fmt_duration(*ms as u64),
        (Unit::Count, Value::Num(n)) => format!("{n:.0}"),
        (Unit::Index, Value::Num(n)) => format!("{n}"),
        (Unit::Price, Value::Num(p)) => format!("{p} SOL"),
        (_, v) => format!("{}", v.as_f64()),
    }
}

pub fn policy_lines(doc: &StrategyDoc) -> Vec<String> {
    let mut out = Vec::new();
    match &doc.sizing {
        Sizing::FixedQuote { amount_atomic } => out.push(format!(
            "Buy {} of a token per entry (virtual funds).",
            fmt_quote(*amount_atomic)
        )),
        Sizing::BudgetBps { bps, max_atomic } => out.push(format!(
            "Spend {} of available virtual budget per entry, capped at {}.",
            fmt_bps(*bps as f64),
            fmt_quote(*max_atomic)
        )),
    }
    let e = &doc.exits;
    if let Some(v) = e.stop_loss_bps {
        out.push(format!("Stop loss: try to exit when the position is down {} from entry. Stops are triggers, not guaranteed fill prices.", fmt_bps(v as f64)));
    }
    if let Some(v) = e.take_profit_bps {
        out.push(format!(
            "Take profit: try to exit when the position is up {}.",
            fmt_bps(v as f64)
        ));
    }
    if let Some(v) = e.trailing_stop_bps {
        out.push(format!(
            "Trailing stop: exit after a {} fall from the highest price seen while holding.",
            fmt_bps(v as f64)
        ));
    }
    if let Some(v) = e.max_hold_ms {
        out.push(format!(
            "Time exit: close any position held longer than {}.",
            fmt_duration(v)
        ));
    }
    if e.exit_when.is_some() {
        out.push("Rule exit: close when the exit rules below are all satisfied.".into());
    }
    let l = &doc.limits;
    out.push(format!(
        "At most {} open position{}, max order {}, slippage tolerance {}.",
        l.max_open_positions,
        if l.max_open_positions == 1 { "" } else { "s" },
        fmt_quote(l.max_order_quote_atomic),
        fmt_bps(l.max_slippage_bps as f64)
    ));
    out.push(format!(
        "Block new entries when market data is older than {}.",
        fmt_duration(l.max_data_age_ms)
    ));
    if l.cooldown_ms > 0 {
        out.push(format!(
            "Wait {} after an entry before entering the same token again.",
            fmt_duration(l.cooldown_ms)
        ));
    }
    if let Some(a) = doc.universe.min_instrument_age_ms {
        out.push(format!("Skip tokens younger than {}.", fmt_duration(a)));
    }
    if let Some(a) = doc.universe.max_instrument_age_ms {
        out.push(format!("Skip tokens older than {}.", fmt_duration(a)));
    }
    out
}
