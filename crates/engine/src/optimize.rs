//! Bounded parameter experiments with chronological train / validation /
//! holdout partitions. Candidates are selected on validation data only; the
//! holdout is evaluated once, for the selected candidate and the baseline.
//! Nothing here can modify a saved or deployed strategy.

use crate::engine::run_backtest;
use crate::types::RunConfig;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use studio_domain::atomic::signed_str;
use studio_market_data::Dataset;
use studio_strategy::{compile, CompileContext, StrategyDoc};

pub const MAX_CANDIDATES: usize = 24;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParamRange {
    /// JSON pointer into the strategy, e.g. "/exits/stopLossBps".
    pub path: String,
    pub values: Vec<serde_json::Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExperimentRequest {
    pub base: StrategyDoc,
    pub params: Vec<ParamRange>,
    #[serde(default = "default_objective")]
    pub objective: String,
    #[serde(default)]
    pub run: Option<RunConfig>,
    #[serde(default = "default_train")]
    pub train_bps: u32,
    #[serde(default = "default_val")]
    pub validation_bps: u32,
}

fn default_objective() -> String {
    "return_over_drawdown".into()
}
fn default_train() -> u32 {
    5_000
}
fn default_val() -> u32 {
    2_500
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowScore {
    #[serde(with = "signed_str")]
    pub net_pnl_atomic: i128,
    pub return_bps: f64,
    pub max_drawdown_bps: u32,
    pub trades: u32,
    pub win_rate: Option<f64>,
    pub score: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub id: String,
    pub is_baseline: bool,
    pub assignments: Vec<(String, serde_json::Value)>,
    pub strategy_hash: String,
    pub train: WindowScore,
    pub validation: WindowScore,
    pub holdout: Option<WindowScore>,
    pub doc: StrategyDoc,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExperimentResult {
    pub objective: String,
    pub windows: Vec<(String, u64, u64)>,
    pub candidates: Vec<Candidate>,
    pub selected_id: String,
    pub holdout_evaluations: u32,
    pub warnings: Vec<String>,
    pub synthetic: bool,
}

const ALLOWED_PREFIXES: [&str; 3] = ["/exits/", "/entry/", "/limits/cooldownMs"];

fn check_path(path: &str) -> Result<(), String> {
    if !ALLOWED_PREFIXES.iter().any(|p| path.starts_with(p)) {
        return Err(format!("Parameter `{path}` cannot be optimized. Allowed: exits, entry literal values, cooldown. Risk limits and sizing stay fixed."));
    }
    if path.starts_with("/entry/") && !path.ends_with("/value") {
        return Err(format!(
            "Entry parameter `{path}` must point at a literal `value`."
        ));
    }
    if path.contains("exitWhen") && !path.ends_with("/value") {
        return Err(format!(
            "Exit-rule parameter `{path}` must point at a literal `value`."
        ));
    }
    Ok(())
}

fn score(objective: &str, ret_bps: f64, dd_bps: u32, trades: u32) -> f64 {
    if trades == 0 {
        return 0.0;
    }
    match objective {
        "net_return" => ret_bps,
        _ => ret_bps / (dd_bps as f64).max(100.0),
    }
}

fn window_run(
    ds: &Arc<Dataset>,
    doc: &StrategyDoc,
    base: &RunConfig,
    from: u64,
    to: u64,
    objective: &str,
) -> Result<(WindowScore, String), String> {
    let c = compile(doc, &CompileContext::default()).map_err(|e| {
        format!(
            "candidate invalid: {}",
            e.iter()
                .map(|i| i.message.clone())
                .collect::<Vec<_>>()
                .join("; ")
        )
    })?;
    let hash = c.hash.clone();
    let mut cfg = base.clone();
    cfg.entry_start_ms = Some(from);
    cfg.entry_end_ms = Some(to);
    cfg.stop_at_ms = Some(to);
    cfg.max_traces = 50;
    let r = run_backtest(ds.clone(), c, cfg, None, None)?;
    let m = &r.metrics;
    Ok((
        WindowScore {
            net_pnl_atomic: m.net_pnl_atomic,
            return_bps: m.net_return_bps,
            max_drawdown_bps: m.max_drawdown_bps,
            trades: m.closed_trades,
            win_rate: m.win_rate,
            score: score(
                objective,
                m.net_return_bps,
                m.max_drawdown_bps,
                m.closed_trades,
            ),
        },
        hash,
    ))
}

pub fn run_experiment(
    ds: Arc<Dataset>,
    req: &ExperimentRequest,
) -> Result<ExperimentResult, String> {
    if req.params.is_empty() {
        return Err("Define at least one parameter range.".into());
    }
    if req.train_bps + req.validation_bps >= 9_500
        || req.train_bps < 2_000
        || req.validation_bps < 1_000
    {
        return Err("Train/validation shares must leave at least 5% for holdout (train ≥ 20%, validation ≥ 10%).".into());
    }
    for p in &req.params {
        check_path(&p.path)?;
        if p.values.is_empty() || p.values.len() > 8 {
            return Err(format!("`{}` needs 1–8 values.", p.path));
        }
    }
    let base_json = serde_json::to_value(&req.base).map_err(|e| e.to_string())?;
    // cartesian product
    let mut combos: Vec<Vec<(String, serde_json::Value)>> = vec![vec![]];
    for p in &req.params {
        let mut next = vec![];
        for c in &combos {
            for v in &p.values {
                let mut c2 = c.clone();
                c2.push((p.path.clone(), v.clone()));
                next.push(c2);
            }
        }
        combos = next;
        if combos.len() > MAX_CANDIDATES {
            return Err(format!("Too many candidates ({}+). The evaluation budget is {MAX_CANDIDATES}; narrow the ranges.", combos.len()));
        }
    }
    let mut docs: Vec<(Vec<(String, serde_json::Value)>, StrategyDoc)> =
        vec![(vec![], req.base.clone())];
    for c in combos {
        let mut j = base_json.clone();
        for (path, v) in &c {
            let slot = j
                .pointer_mut(path)
                .ok_or_else(|| format!("Path `{path}` does not exist in the base strategy."))?;
            *slot = v.clone();
        }
        let d: StrategyDoc =
            serde_json::from_value(j).map_err(|e| format!("candidate invalid: {e}"))?;
        if d != req.base {
            docs.push((c, d));
        }
    }
    let m = &ds.manifest;
    let base_cfg = req.run.clone().unwrap_or_default();
    let w0 = m.interval_start_ms + base_cfg.warmup_ms;
    let span = m.interval_end_ms - w0;
    let w1 = w0 + span * req.train_bps as u64 / 10_000;
    let w2 = w1 + span * req.validation_bps as u64 / 10_000;
    let w3 = m.interval_end_ms;
    let objective = req.objective.clone();

    // evaluate train + validation in parallel (bounded threads)
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(2)
        .min(8);
    let results: Vec<Result<(WindowScore, WindowScore, String), String>> =
        std::thread::scope(|s| {
            #[allow(clippy::type_complexity)]
            let chunks: Vec<
                Vec<(usize, &(Vec<(String, serde_json::Value)>, StrategyDoc))>,
            > = {
                let mut ch: Vec<Vec<_>> = (0..threads).map(|_| vec![]).collect();
                for (i, d) in docs.iter().enumerate() {
                    ch[i % threads].push((i, d));
                }
                ch
            };
            let handles: Vec<_> = chunks
                .into_iter()
                .map(|chunk| {
                    let ds = ds.clone();
                    let cfg = base_cfg.clone();
                    let objective = objective.clone();
                    s.spawn(move || {
                        chunk
                            .into_iter()
                            .map(|(i, (_, doc))| {
                                let r = (|| {
                                    let (train, hash) =
                                        window_run(&ds, doc, &cfg, w0, w1, &objective)?;
                                    let (val, _) = window_run(&ds, doc, &cfg, w1, w2, &objective)?;
                                    Ok((train, val, hash))
                                })();
                                (i, r)
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            #[allow(clippy::type_complexity)]
            let mut all: Vec<(
                usize,
                Result<(WindowScore, WindowScore, String), String>,
            )> = handles
                .into_iter()
                .flat_map(|h| h.join().expect("worker"))
                .collect();
            all.sort_by_key(|(i, _)| *i);
            all.into_iter().map(|(_, r)| r).collect()
        });
    let mut candidates = Vec::new();
    for (i, ((assign, doc), r)) in docs.into_iter().zip(results).enumerate() {
        let (train, validation, hash) = r?;
        candidates.push(Candidate {
            id: if i == 0 {
                "baseline".into()
            } else {
                format!("cand_{i:02}")
            },
            is_baseline: i == 0,
            assignments: assign,
            strategy_hash: hash,
            train,
            validation,
            holdout: None,
            doc,
        });
    }
    // select on validation only; ties → fewer changes, then id
    let selected = candidates
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| {
            a.validation
                .score
                .partial_cmp(&b.validation.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(b.assignments.len().cmp(&a.assignments.len()))
                .then(b.id.cmp(&a.id))
        })
        .map(|(i, _)| i)
        .unwrap_or(0);
    let mut holdout_evals = 0;
    for idx in if selected == 0 {
        vec![0]
    } else {
        vec![0, selected]
    } {
        let (h, _) = window_run(
            &ds,
            &candidates[idx].doc.clone(),
            &base_cfg,
            w2,
            w3,
            &objective,
        )?;
        candidates[idx].holdout = Some(h);
        holdout_evals += 1;
    }
    let mut warnings = vec![
        format!("{} candidates were compared on the validation window; the best validation score is biased upward by selection.", candidates.len()),
        "The holdout window was evaluated once, only for the baseline and the selected candidate.".into(),
        "Results come from synthetic demo data and say nothing about live profitability.".into(),
    ];
    let sel = &candidates[selected];
    if sel.validation.trades < 10 {
        warnings.push(format!(
            "Only {} validation trades: too few to distinguish skill from noise.",
            sel.validation.trades
        ));
    }
    if let Some(h) = &sel.holdout {
        if h.return_bps < 0.0 && sel.validation.return_bps > 0.0 {
            warnings.push("The selected candidate lost money on the holdout: validation performance did not generalize.".into());
        }
    }
    Ok(ExperimentResult {
        objective,
        windows: vec![
            ("train".into(), w0, w1),
            ("validation".into(), w1, w2),
            ("holdout".into(), w2, w3),
        ],
        selected_id: candidates[selected].id.clone(),
        candidates,
        holdout_evaluations: holdout_evals,
        warnings,
        synthetic: ds.manifest.synthetic,
    })
}
