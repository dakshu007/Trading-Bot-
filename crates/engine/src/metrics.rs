//! Performance metrics with explicit definitions. Undefined metrics are
//! `None` (never NaN/Infinity); zero-trade runs report zero trades rather
//! than fabricated statistics.

use crate::types::*;
use serde::Serialize;
use studio_domain::atomic::{as_str, signed_str};
use studio_simulator::FillOutcome;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Metrics {
    #[serde(with = "as_str")]
    pub start_equity_atomic: u128,
    #[serde(with = "as_str")]
    pub end_equity_atomic: u128,
    #[serde(with = "signed_str")]
    pub net_pnl_atomic: i128,
    pub net_return_bps: f64,
    #[serde(with = "signed_str")]
    pub realized_pnl_atomic: i128,
    #[serde(with = "signed_str")]
    pub unrealized_pnl_atomic: i128,
    #[serde(with = "signed_str")]
    pub gross_pnl_atomic: i128,
    #[serde(with = "as_str")]
    pub network_fees_atomic: u128,
    #[serde(with = "as_str")]
    pub venue_fees_atomic: u128,
    pub max_drawdown_bps: u32,
    pub closed_trades: u32,
    pub wins: u32,
    pub losses: u32,
    pub win_rate: Option<f64>,
    pub profit_factor: Option<f64>,
    pub avg_trade_bps: Option<f64>,
    pub best_trade_bps: Option<f64>,
    pub worst_trade_bps: Option<f64>,
    pub avg_hold_ms: Option<u64>,
    pub time_in_market_bps: u32,
    #[serde(with = "as_str")]
    pub turnover_atomic: u128,
    pub sharpe_per_sample: Option<f64>,
    pub sortino_per_sample: Option<f64>,
    pub sample_interval_ms: u64,
    pub samples: usize,
    pub orders: u32,
    pub fills: u32,
    pub failed: u32,
    pub expired: u32,
    pub unresolved: u32,
    pub fill_rate: Option<f64>,
    pub avg_fill_delay_ms: Option<f64>,
    pub benchmark_label: String,
    pub benchmark_return_bps: f64,
    pub return_histogram: Vec<HistBucket>,
    pub definitions: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistBucket {
    pub from_bps: i32,
    pub to_bps: i32,
    pub count: u32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartitionMetrics {
    pub name: String,
    pub from_ms: u64,
    pub to_ms: u64,
    #[serde(with = "signed_str")]
    pub net_pnl_atomic: i128,
    pub return_bps: f64,
    pub closed_trades: u32,
    pub win_rate: Option<f64>,
    pub max_drawdown_bps: u32,
}

fn max_dd(points: &[&EquityPoint]) -> u32 {
    let mut peak = 0u128;
    let mut dd = 0u32;
    for p in points {
        peak = peak.max(p.equity_atomic);
        if peak > 0 && p.equity_atomic < peak {
            dd = dd.max(((peak - p.equity_atomic) * 10_000 / peak) as u32);
        }
    }
    dd
}

pub fn compute_metrics(
    start: u128,
    equity: &[EquityPoint],
    trades: &[ClosedTrade],
    open: &[Position],
    orders: &[Order],
    _from: u64,
    _to: u64,
) -> Metrics {
    let end = equity.last().map(|p| p.equity_atomic).unwrap_or(start);
    let net = end as i128 - start as i128;
    let realized: i128 = trades.iter().map(|t| t.pnl_atomic).sum();
    let unrealized: i128 = open.iter().map(|p| p.unrealized_atomic).sum();
    let mut network = 0u128;
    let mut venue = 0u128;
    let mut turnover = 0u128;
    let (mut fills, mut failed, mut expired, mut unresolved) = (0u32, 0u32, 0u32, 0u32);
    let mut delay_sum = 0u64;
    for o in orders {
        match &o.outcome {
            Some(FillOutcome::Filled {
                amount_in,
                amount_out,
                venue_fee,
                network_fee,
            }) => {
                fills += 1;
                network += network_fee;
                delay_sum += o.arrival_ms - o.created_ms;
                if o.side == "buy" {
                    venue += venue_fee;
                    turnover += amount_in;
                } else {
                    if amount_in > venue_fee {
                        venue += amount_out * venue_fee / (amount_in - venue_fee);
                    }
                    turnover += amount_out;
                }
            }
            Some(FillOutcome::Failed { network_fee, .. }) => {
                failed += 1;
                network += network_fee;
            }
            Some(FillOutcome::Expired { .. }) => expired += 1,
            None => unresolved += 1,
        }
    }
    let n = trades.len() as u32;
    let wins = trades.iter().filter(|t| t.pnl_atomic > 0).count() as u32;
    let losses = trades.iter().filter(|t| t.pnl_atomic < 0).count() as u32;
    let gross_win: i128 = trades
        .iter()
        .filter(|t| t.pnl_atomic > 0)
        .map(|t| t.pnl_atomic)
        .sum();
    let gross_loss: i128 = trades
        .iter()
        .filter(|t| t.pnl_atomic < 0)
        .map(|t| -t.pnl_atomic)
        .sum();
    let rets: Vec<f64> = trades.iter().map(|t| t.return_bps).collect();
    let avg = |v: &[f64]| {
        if v.is_empty() {
            None
        } else {
            Some(v.iter().sum::<f64>() / v.len() as f64)
        }
    };
    // per-sample equity returns
    let sample_rets: Vec<f64> = equity
        .windows(2)
        .filter(|w| w[0].equity_atomic > 0)
        .map(|w| w[1].equity_atomic as f64 / w[0].equity_atomic as f64 - 1.0)
        .collect();
    let (sharpe, sortino) = if sample_rets.len() >= 30 {
        let m = sample_rets.iter().sum::<f64>() / sample_rets.len() as f64;
        let var = sample_rets.iter().map(|r| (r - m).powi(2)).sum::<f64>()
            / (sample_rets.len() - 1) as f64;
        let dvar =
            sample_rets.iter().map(|r| r.min(0.0).powi(2)).sum::<f64>() / sample_rets.len() as f64;
        let sd = var.sqrt();
        let dsd = dvar.sqrt();
        (
            if sd > 1e-15 { Some(m / sd) } else { None },
            if dsd > 1e-15 { Some(m / dsd) } else { None },
        )
    } else {
        (None, None)
    };
    let in_market = equity.iter().filter(|p| p.positions_atomic > 0).count();
    let edges: [i32; 9] = [-5000, -2000, -1000, -500, 0, 500, 1000, 2000, 5000];
    let mut hist: Vec<HistBucket> = Vec::new();
    for i in 0..=edges.len() {
        let from = if i == 0 { -10_000 } else { edges[i - 1] };
        let to = if i == edges.len() {
            1_000_000
        } else {
            edges[i]
        };
        hist.push(HistBucket {
            from_bps: from,
            to_bps: to,
            count: 0,
        });
    }
    for r in &rets {
        let idx = edges
            .iter()
            .position(|e| *r < *e as f64)
            .unwrap_or(edges.len());
        hist[idx].count += 1;
    }
    let sample_interval = if equity.len() >= 2 {
        equity[1].t_ms - equity[0].t_ms
    } else {
        0
    };
    let refs: Vec<&EquityPoint> = equity.iter().collect();
    Metrics {
        start_equity_atomic: start,
        end_equity_atomic: end,
        net_pnl_atomic: net,
        net_return_bps: if start > 0 { net as f64 / start as f64 * 10_000.0 } else { 0.0 },
        realized_pnl_atomic: realized,
        unrealized_pnl_atomic: unrealized,
        gross_pnl_atomic: net + network as i128 + venue as i128,
        network_fees_atomic: network,
        venue_fees_atomic: venue,
        max_drawdown_bps: max_dd(&refs),
        closed_trades: n,
        wins,
        losses,
        win_rate: if n > 0 { Some(wins as f64 / n as f64) } else { None },
        profit_factor: if gross_loss > 0 && n > 0 { Some(gross_win as f64 / gross_loss as f64) } else { None },
        avg_trade_bps: avg(&rets),
        best_trade_bps: rets.iter().cloned().reduce(f64::max),
        worst_trade_bps: rets.iter().cloned().reduce(f64::min),
        avg_hold_ms: if n > 0 { Some(trades.iter().map(|t| t.exit_ms - t.entry_ms).sum::<u64>() / n as u64) } else { None },
        time_in_market_bps: if equity.is_empty() { 0 } else { (in_market * 10_000 / equity.len()) as u32 },
        turnover_atomic: turnover,
        sharpe_per_sample: sharpe,
        sortino_per_sample: sortino,
        sample_interval_ms: sample_interval,
        samples: equity.len(),
        orders: orders.len() as u32,
        fills,
        failed,
        expired,
        unresolved,
        fill_rate: if orders.is_empty() { None } else { Some(fills as f64 / orders.len() as f64) },
        avg_fill_delay_ms: if fills > 0 { Some(delay_sum as f64 / fills as f64) } else { None },
        benchmark_label: "Cash (no trades, same virtual capital)".into(),
        benchmark_return_bps: 0.0,
        return_histogram: hist,
        definitions: vec![
            "Equity = cash + reserved + open positions marked at pool spot price (not liquidation value).".into(),
            "Net P&L = ending equity − starting virtual capital; includes all venue and network fees.".into(),
            "Realized P&L = sale proceeds − cost basis (incl. entry network fee) − exit network fee, closed trades only.".into(),
            "Win rate = profitable closed trades / closed trades; open positions excluded.".into(),
            "Profit factor = gross winning P&L / |gross losing P&L|; undefined without losing trades.".into(),
            "Sharpe/Sortino = mean / stdev of per-sample equity returns, not annualized, risk-free rate 0; shown only with ≥ 30 samples.".into(),
            "Venue fees on sells are charged in tokens and valued at the execution price for reporting.".into(),
        ],
    }
}

pub fn partition_metrics(
    name: &str,
    equity: &[EquityPoint],
    trades: &[ClosedTrade],
    from: u64,
    to: u64,
) -> PartitionMetrics {
    let pts: Vec<&EquityPoint> = equity
        .iter()
        .filter(|p| p.t_ms >= from && p.t_ms < to)
        .collect();
    let start = equity
        .iter()
        .rfind(|p| p.t_ms <= from)
        .or(pts.first().copied())
        .map(|p| p.equity_atomic)
        .unwrap_or(0);
    let end = pts.last().map(|p| p.equity_atomic).unwrap_or(start);
    let tr: Vec<&ClosedTrade> = trades
        .iter()
        .filter(|t| t.exit_ms >= from && t.exit_ms < to)
        .collect();
    let n = tr.len() as u32;
    let wins = tr.iter().filter(|t| t.pnl_atomic > 0).count() as u32;
    PartitionMetrics {
        name: name.into(),
        from_ms: from,
        to_ms: to,
        net_pnl_atomic: end as i128 - start as i128,
        return_bps: if start > 0 {
            (end as f64 / start as f64 - 1.0) * 10_000.0
        } else {
            0.0
        },
        closed_trades: n,
        win_rate: if n > 0 {
            Some(wins as f64 / n as f64)
        } else {
            None
        },
        max_drawdown_bps: max_dd(&pts),
    }
}
