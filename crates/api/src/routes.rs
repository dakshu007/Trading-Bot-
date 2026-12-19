use crate::*;
use axum::extract::{Path, Query};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::Extension;
use serde::Deserialize;
use serde_json::{json, Value};
use std::convert::Infallible;
use std::sync::atomic::AtomicBool;
use studio_ai::{AssistantRequest, ModelProvider};
use studio_domain::{parse_decimal_to_atomic, QUOTE_DECIMALS};
use studio_engine::{run_backtest, run_experiment, ExperimentRequest, RunConfig, ENGINE_VERSION};
use studio_market_data::{candles, venue_registry};
use studio_strategy::{compile, semantic_diff, CompileContext, StrategyDoc, ValidationReport};
use tokio_stream::wrappers::ReceiverStream;

pub struct Job {
    pub id: String,
    pub workspace: String,
    pub kind: String,
    pub status: String,
    pub created_ms: u64,
    pub progress: Arc<AtomicU64>,
    pub total: u64,
    pub cancel: Arc<AtomicBool>,
    pub summary: Value,
    pub result: Option<Arc<Value>>,
    pub error: Option<String>,
}

impl Job {
    fn view(&self, with_result: bool) -> Value {
        let p = self.progress.load(Ordering::Relaxed);
        json!({
            "id": self.id, "kind": self.kind, "status": self.status, "createdMs": self.created_ms,
            "progress": if self.total > 0 { (p as f64 / self.total as f64).min(1.0) } else { 0.0 },
            "summary": self.summary, "error": self.error,
            "result": if with_result { self.result.as_ref().map(|r| (**r).clone()) } else { None },
        })
    }
}

pub fn restore_jobs(app: &St) {
    let store = app.store.lock().unwrap();
    let mut jobs = app.jobs.lock().unwrap();
    for (id, (ws, kind, meta)) in &store.runs {
        jobs.insert(
            id.clone(),
            Job {
                id: id.clone(),
                workspace: ws.clone(),
                kind: kind.clone(),
                status: meta
                    .get("status")
                    .and_then(|s| s.as_str())
                    .unwrap_or("completed")
                    .into(),
                created_ms: meta.get("createdMs").and_then(|v| v.as_u64()).unwrap_or(0),
                progress: Arc::new(AtomicU64::new(1)),
                total: 1,
                cancel: Arc::new(AtomicBool::new(false)),
                summary: meta.clone(),
                result: None,
                error: None,
            },
        );
    }
}

fn compile_ctx() -> CompileContext {
    CompileContext::default()
}

// ---------------------------------------------------------------- health/meta

pub async fn health(State(st): State<St>) -> Json<Value> {
    Json(json!({
        "status": "ok",
        "mode": "demo",
        "liveTradingEnabled": false,
        "engineVersion": ENGINE_VERSION,
        "dataSource": "fixture",
        "dataLabel": st.ds.manifest.label,
        "modelProvider": st.cfg.model.provider,
        "uptimeMs": st.started.elapsed().as_millis() as u64,
    }))
}

pub async fn meta(State(st): State<St>, Extension(ws): Extension<Ws>) -> Json<Value> {
    let emergency = st.store.lock().unwrap().emergency(&ws.0);
    Json(json!({
        "workspace": ws.0,
        "mode": "demo",
        "liveTradingEnabled": false,
        "emergencyStop": emergency,
        "venues": venue_registry(),
        "costProfiles": studio_simulator::cost_profiles(),
        "dataset": st.ds.manifest,
        "instruments": st.ds.instruments.len(),
        "models": st.cfg.model,
        "engineVersion": ENGINE_VERSION,
    }))
}

pub async fn features() -> Json<Value> {
    Json(
        json!({"features": studio_strategy::feature_catalog(), "intervalsMs": studio_strategy::catalog::ALLOWED_INTERVALS_MS}),
    )
}

pub async fn templates() -> Json<Value> {
    let list: Vec<Value> = studio_strategy::templates::templates()
        .into_iter()
        .map(|t| {
            let rep = ValidationReport::from_result(&compile(&t.doc, &compile_ctx()));
            json!({"id": t.id, "level": t.level, "summary": t.summary, "doc": t.doc, "validation": rep})
        })
        .collect();
    Json(json!({"templates": list}))
}

// ---------------------------------------------------------------- markets

#[derive(Deserialize)]
pub struct MarketQuery {
    q: Option<String>,
}

pub async fn markets(State(st): State<St>, Query(q): Query<MarketQuery>) -> Json<Value> {
    let needle = q.q.unwrap_or_default().to_lowercase();
    let rows: Vec<&MarketRow> = st
        .markets
        .iter()
        .filter(|r| {
            needle.is_empty()
                || r.symbol.to_lowercase().contains(&needle)
                || r.name.to_lowercase().contains(&needle)
                || r.id.to_lowercase().starts_with(&needle)
        })
        .collect();
    Json(json!({
        "asOfMs": st.ds.manifest.interval_end_ms - 1,
        "dataLabel": st.ds.manifest.label,
        "synthetic": true,
        "rows": rows,
    }))
}

pub async fn market_detail(State(st): State<St>, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    let idx = st
        .ds
        .instrument_index(&id)
        .ok_or_else(|| ApiError::not_found("instrument"))?;
    let meta = &st.ds.instruments[idx as usize];
    let venue = &st.ds.venues[meta.venue as usize];
    let end = st.ds.manifest.interval_end_ms - 1;
    let cs = candles(&st.ds, idx, 60_000, end);
    let recent: Vec<&studio_domain::MarketEvent> = st
        .ds
        .events
        .iter()
        .rev()
        .filter(|e| e.inst == idx)
        .take(40)
        .collect();
    let row = st.markets.iter().find(|r| r.id == id);
    let gaps: Vec<_> = st
        .ds
        .manifest
        .missing_intervals
        .iter()
        .filter(|g| g.venue == venue.id)
        .collect();
    let events_total = st.ds.events.iter().filter(|e| e.inst == idx).count();
    Ok(Json(json!({
        "instrument": meta, "venue": venue, "row": row, "candles": cs, "recentEvents": recent,
        "coverage": {"fromMs": meta.created_ms.max(st.ds.manifest.interval_start_ms), "toMs": end, "events": events_total, "missingIntervals": gaps},
        "dataLabel": st.ds.manifest.label, "synthetic": true,
        "safetyNote": "Token safety is Unknown: fixtures carry no verified safety data, and metadata is untrusted.",
    })))
}

// ---------------------------------------------------------------- assistant

pub async fn assistant(
    State(st): State<St>,
    Json(req): Json<AssistantRequest>,
) -> impl IntoResponse {
    st.assistant_requests.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = tokio::sync::mpsc::channel::<Result<Event, Infallible>>(64);
    let cfg = st.cfg.model.clone();
    tokio::spawn(async move {
        let resp = studio_ai::mock::MockModelProvider.respond(&req, &cfg);
        let send = |name: &str, data: Value| Event::default().event(name).data(data.to_string());
        if tx
            .send(Ok(send("meta", json!({"provenance": resp.provenance}))))
            .await
            .is_err()
        {
            return;
        }
        let words: Vec<&str> = resp.summary.split_inclusive(' ').collect();
        for chunk in words.chunks(3) {
            tokio::time::sleep(std::time::Duration::from_millis(28)).await;
            if tx
                .send(Ok(send("delta", json!({"text": chunk.concat()}))))
                .await
                .is_err()
            {
                return; // client cancelled
            }
        }
        let validation = resp
            .proposed_strategy
            .as_ref()
            .map(|d| ValidationReport::from_result(&compile(d, &compile_ctx())));
        let diff = match (&req.current, &resp.proposed_strategy) {
            (Some(a), Some(b)) => Some(semantic_diff(a, b)),
            _ => None,
        };
        let _ = tx
            .send(Ok(send(
                "result",
                json!({"response": resp, "validation": validation, "diff": diff}),
            )))
            .await;
        let _ = tx.send(Ok(send("done", json!({})))).await;
    });
    Sse::new(ReceiverStream::new(rx)).keep_alive(KeepAlive::default())
}

// ---------------------------------------------------------------- strategies

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidateBody {
    doc: Value,
    #[serde(default)]
    against: Option<StrategyDoc>,
}

#[allow(clippy::result_large_err)]
fn parse_doc(v: &Value) -> Result<StrategyDoc, ValidationReport> {
    studio_strategy::compile::parse_doc(v).map_err(|e| ValidationReport::from_result(&Err(e)))
}

pub async fn validate(Json(b): Json<ValidateBody>) -> Json<Value> {
    match parse_doc(&b.doc) {
        Err(rep) => Json(json!({"validation": rep})),
        Ok(doc) => {
            let r = compile(&doc, &compile_ctx());
            let diff = b.against.as_ref().map(|a| semantic_diff(a, &doc));
            Json(json!({"validation": ValidationReport::from_result(&r), "diff": diff}))
        }
    }
}

fn strategy_summary(s: &StrategyRec) -> Value {
    let latest = s.versions.last();
    json!({"id": s.id, "name": s.name, "createdMs": s.created_ms, "versions": s.versions.len(), "latestVersion": latest.map(|v| v.version), "latestHash": latest.map(|v| v.hash.clone()), "updatedMs": latest.map(|v| v.created_ms)})
}

pub async fn list_strategies(State(st): State<St>, Extension(ws): Extension<Ws>) -> Json<Value> {
    let s = st.store.lock().unwrap();
    let mut list: Vec<Value> = s
        .strategies
        .values()
        .filter(|x| x.workspace == ws.0)
        .map(strategy_summary)
        .collect();
    list.reverse();
    Json(json!({"strategies": list}))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateStrategy {
    doc: Value,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    provenance: Option<Value>,
    #[serde(default)]
    parent_version: Option<u32>,
}

pub(crate) fn validated(doc: &Value) -> ApiResult<(StrategyDoc, String)> {
    let parsed = parse_doc(doc).map_err(|rep| {
        ApiError::bad(
            "invalid_strategy",
            rep.errors
                .first()
                .map(|e| e.message.clone())
                .unwrap_or_default(),
        )
    })?;
    match compile(&parsed, &compile_ctx()) {
        Ok(c) => Ok((c.doc, c.hash)),
        Err(errs) => Err(ApiError::bad(
            "invalid_strategy",
            errs.iter()
                .map(|e| format!("{}: {}", e.path, e.message))
                .collect::<Vec<_>>()
                .join("; "),
        )),
    }
}

pub(crate) fn clean_source(s: Option<String>) -> String {
    match s.as_deref() {
        Some("assistant") => "assistant".into(),
        Some("template") => "template".into(),
        Some("live_variant") => "live_variant".into(),
        _ => "manual".into(),
    }
}

pub async fn create_strategy(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Json(b): Json<CreateStrategy>,
) -> ApiResult<Json<Value>> {
    let (doc, hash) = validated(&b.doc)?;
    let mut s = st.store.lock().unwrap();
    let id = s.next_id("str");
    let v = VersionRec {
        version: 1,
        hash,
        doc: doc.clone(),
        created_ms: now_ms(),
        parent: None,
        note: b
            .note
            .unwrap_or_else(|| "Initial version".into())
            .chars()
            .take(500)
            .collect(),
        source: clean_source(b.source),
        provenance: b.provenance,
    };
    let rec = StrategyRec {
        id: id.clone(),
        workspace: ws.0.clone(),
        name: doc.name.clone(),
        created_ms: now_ms(),
        versions: vec![v],
    };
    s.commit(Record::Strategy { rec: rec.clone() })
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "storage", e.to_string()))?;
    s.audit(
        &ws.0,
        "strategy.create",
        &id,
        format!("v1 {}", rec.versions[0].hash),
    );
    Ok(Json(json!({"strategy": rec})))
}

pub(crate) fn owned_strategy(s: &Store, ws: &str, id: &str) -> ApiResult<StrategyRec> {
    s.strategies
        .get(id)
        .filter(|x| x.workspace == ws)
        .cloned()
        .ok_or_else(|| ApiError::not_found("strategy"))
}

pub async fn get_strategy(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let s = st.store.lock().unwrap();
    let rec = owned_strategy(&s, &ws.0, &id)?;
    let versions: Vec<Value> = rec
        .versions
        .iter()
        .map(|v| {
            let rep = ValidationReport::from_result(&compile(&v.doc, &compile_ctx()));
            json!({"version": v.version, "hash": v.hash, "doc": v.doc, "createdMs": v.created_ms, "parent": v.parent, "note": v.note, "source": v.source, "provenance": v.provenance, "rules": rep.rules, "policyLines": rep.policy_lines})
        })
        .collect();
    Ok(Json(
        json!({"strategy": {"id": rec.id, "name": rec.name, "createdMs": rec.created_ms, "versions": versions}}),
    ))
}

pub async fn list_versions(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let s = st.store.lock().unwrap();
    let rec = owned_strategy(&s, &ws.0, &id)?;
    Ok(Json(
        json!({"versions": rec.versions.iter().map(|v| json!({"version": v.version, "hash": v.hash, "createdMs": v.created_ms, "parent": v.parent, "note": v.note, "source": v.source})).collect::<Vec<_>>()}),
    ))
}

pub async fn create_version(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Path(id): Path<String>,
    Json(b): Json<CreateStrategy>,
) -> ApiResult<Json<Value>> {
    let (doc, hash) = validated(&b.doc)?;
    let mut s = st.store.lock().unwrap();
    let rec = owned_strategy(&s, &ws.0, &id)?;
    let latest = rec.versions.last().expect("strategy has a version");
    if rec.versions.iter().any(|v| v.hash == hash) {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "no_semantic_change",
            "An identical version already exists (same content hash).",
        ));
    }
    let v = VersionRec {
        version: latest.version + 1,
        hash,
        doc,
        created_ms: now_ms(),
        parent: Some(b.parent_version.unwrap_or(latest.version)),
        note: b.note.unwrap_or_default().chars().take(500).collect(),
        source: clean_source(b.source),
        provenance: b.provenance,
    };
    s.commit(Record::Version {
        strategy_id: id.clone(),
        rec: v.clone(),
    })
    .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "storage", e.to_string()))?;
    s.audit(
        &ws.0,
        "strategy.version",
        &id,
        format!("v{} {}", v.version, v.hash),
    );
    Ok(Json(json!({"version": v})))
}

#[derive(Deserialize)]
pub struct DiffQuery {
    from: u32,
    to: u32,
}

pub async fn diff_versions(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Path(id): Path<String>,
    Query(q): Query<DiffQuery>,
) -> ApiResult<Json<Value>> {
    let s = st.store.lock().unwrap();
    let rec = owned_strategy(&s, &ws.0, &id)?;
    let a = rec
        .versions
        .iter()
        .find(|v| v.version == q.from)
        .ok_or_else(|| ApiError::not_found("version"))?;
    let b = rec
        .versions
        .iter()
        .find(|v| v.version == q.to)
        .ok_or_else(|| ApiError::not_found("version"))?;
    Ok(Json(
        json!({"from": a.version, "to": b.version, "diff": semantic_diff(&a.doc, &b.doc)}),
    ))
}

// ---------------------------------------------------------------- backtests

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BacktestBody {
    strategy_id: String,
    version: u32,
    #[serde(default)]
    capital_sol: Option<String>,
    #[serde(default)]
    cost_profile_id: Option<String>,
    #[serde(default)]
    seed: Option<u64>,
    #[serde(default)]
    latency_override_ms: Option<u64>,
    #[serde(default)]
    failure_override_ppm: Option<u32>,
    #[serde(default)]
    warmup_ms: Option<u64>,
    #[serde(default)]
    in_sample_bps: Option<u32>,
}

pub fn run_config(
    capital: Option<&str>,
    cost: Option<String>,
    seed: Option<u64>,
) -> ApiResult<RunConfig> {
    let mut cfg = RunConfig::default();
    if let Some(c) = capital {
        let a = parse_decimal_to_atomic(c, QUOTE_DECIMALS).ok_or_else(|| {
            ApiError::bad(
                "invalid_capital",
                "Capital must be a positive SOL amount like \"10\" or \"2.5\".",
            )
        })?;
        if !(100_000_000..=1_000_000 * 1_000_000_000).contains(&a) {
            return Err(ApiError::bad(
                "invalid_capital",
                "Virtual capital must be between 0.1 and 1,000,000 SOL.",
            ));
        }
        cfg.initial_capital_atomic = a;
    }
    if let Some(p) = cost {
        if studio_simulator::cost_profile(&p).is_none() {
            return Err(ApiError::bad(
                "unknown_cost_profile",
                "Unknown cost profile.",
            ));
        }
        cfg.cost_profile_id = p;
    }
    if let Some(s) = seed {
        cfg.seed = s;
    }
    Ok(cfg)
}

fn strategy_version(
    st: &St,
    ws: &str,
    id: &str,
    version: u32,
) -> ApiResult<(StrategyRec, VersionRec)> {
    let s = st.store.lock().unwrap();
    let rec = owned_strategy(&s, ws, id)?;
    let v = rec
        .versions
        .iter()
        .find(|v| v.version == version)
        .cloned()
        .ok_or_else(|| ApiError::not_found("version"))?;
    Ok((rec, v))
}

pub async fn create_backtest(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Json(b): Json<BacktestBody>,
) -> ApiResult<Json<Value>> {
    let (rec, v) = strategy_version(&st, &ws.0, &b.strategy_id, b.version)?;
    let mut cfg = run_config(b.capital_sol.as_deref(), b.cost_profile_id.clone(), b.seed)?;
    cfg.latency_override_ms = b.latency_override_ms.map(|x| x.min(60_000));
    cfg.failure_override_ppm = b.failure_override_ppm.map(|x| x.min(1_000_000));
    if let Some(w) = b.warmup_ms {
        cfg.warmup_ms = w.min(3_600_000);
    }
    if let Some(s) = b.in_sample_bps {
        cfg.in_sample_bps = s.clamp(1_000, 9_000);
    }
    let compiled = compile(&v.doc, &compile_ctx())
        .map_err(|_| ApiError::bad("invalid_strategy", "Stored version no longer compiles"))?;
    let running = st
        .jobs
        .lock()
        .unwrap()
        .values()
        .filter(|j| j.workspace == ws.0 && j.status == "running")
        .count();
    if running >= 4 {
        return Err(ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "too_many_jobs",
            "At most 4 concurrent research jobs per workspace.",
        ));
    }
    let id = st.store.lock().unwrap().next_id("bt");
    let progress = Arc::new(AtomicU64::new(0));
    let cancel = Arc::new(AtomicBool::new(false));
    let summary = json!({"strategyId": rec.id, "strategyName": v.doc.name, "version": v.version, "hash": v.hash, "createdMs": now_ms(), "costProfileId": cfg.cost_profile_id, "capitalAtomic": cfg.initial_capital_atomic.to_string(), "seed": cfg.seed, "status": "running"});
    st.jobs.lock().unwrap().insert(
        id.clone(),
        Job {
            id: id.clone(),
            workspace: ws.0.clone(),
            kind: "backtest".into(),
            status: "running".into(),
            created_ms: now_ms(),
            progress: progress.clone(),
            total: st.ds.events.len() as u64,
            cancel: cancel.clone(),
            summary,
            result: None,
            error: None,
        },
    );
    st.store.lock().unwrap().audit(
        &ws.0,
        "backtest.create",
        &id,
        format!("{} v{}", rec.id, v.version),
    );
    let st2 = st.clone();
    let id2 = id.clone();
    tokio::task::spawn_blocking(move || {
        let r = run_backtest(st2.ds.clone(), compiled, cfg, Some(progress), Some(cancel));
        let mut jobs = st2.jobs.lock().unwrap();
        let job = jobs.get_mut(&id2).expect("job");
        match r {
            Ok(res) => {
                let value = serde_json::to_value(&res).unwrap_or(Value::Null);
                job.status = if res.cancelled {
                    "cancelled".into()
                } else {
                    "completed".into()
                };
                let m = &res.metrics;
                if let Some(o) = job.summary.as_object_mut() {
                    o.insert("status".into(), json!(job.status));
                    o.insert("netPnlAtomic".into(), json!(m.net_pnl_atomic.to_string()));
                    o.insert("netReturnBps".into(), json!(m.net_return_bps));
                    o.insert("trades".into(), json!(m.closed_trades));
                    o.insert("maxDrawdownBps".into(), json!(m.max_drawdown_bps));
                    o.insert("winRate".into(), json!(m.win_rate));
                    o.insert("decisionsHash".into(), json!(res.hashes.decisions));
                    o.insert("ledgerHash".into(), json!(res.hashes.ledger));
                    o.insert("wallMs".into(), json!(res.wall_ms));
                }
                let mut s = st2.store.lock().unwrap();
                s.save_run_result(&id2, &value);
                let _ = s.commit(Record::Run {
                    id: id2.clone(),
                    workspace: job.workspace.clone(),
                    kind: "backtest".into(),
                    meta: job.summary.clone(),
                });
                job.result = Some(Arc::new(value));
            }
            Err(e) => {
                job.status = "failed".into();
                job.error = Some(e);
            }
        }
    });
    Ok(Json(json!({"id": id})))
}

fn job_for(st: &St, ws: &str, id: &str, kind: &str) -> ApiResult<Value> {
    let mut jobs = st.jobs.lock().unwrap();
    let job = jobs
        .get_mut(id)
        .filter(|j| j.workspace == ws && j.kind == kind)
        .ok_or_else(|| ApiError::not_found(kind))?;
    if job.result.is_none() && (job.status == "completed" || job.status == "cancelled") {
        job.result = st.store.lock().unwrap().load_run_result(id).map(Arc::new);
    }
    Ok(job.view(true))
}

pub async fn list_backtests(State(st): State<St>, Extension(ws): Extension<Ws>) -> Json<Value> {
    let jobs = st.jobs.lock().unwrap();
    let mut list: Vec<Value> = jobs
        .values()
        .filter(|j| j.workspace == ws.0 && j.kind == "backtest")
        .map(|j| j.view(false))
        .collect();
    list.sort_by(|a, b| b["id"].as_str().cmp(&a["id"].as_str()));
    Json(json!({"backtests": list}))
}

pub async fn get_backtest(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    Ok(Json(job_for(&st, &ws.0, &id, "backtest")?))
}

pub async fn cancel_backtest(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let jobs = st.jobs.lock().unwrap();
    let job = jobs
        .get(&id)
        .filter(|j| j.workspace == ws.0)
        .ok_or_else(|| ApiError::not_found("backtest"))?;
    job.cancel.store(true, Ordering::Relaxed);
    Ok(Json(json!({"id": id, "cancelRequested": true})))
}

pub async fn export_backtest(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let v = job_for(&st, &ws.0, &id, "backtest")?;
    let body = json!({
        "export": {"label": "SYNTHETIC DEMO DATA — simulated results, not real trades", "generatedMs": now_ms(), "engineVersion": ENGINE_VERSION, "dataset": st.ds.manifest},
        "backtest": v,
    });
    Ok((
        [
            ("content-type", "application/json"),
            (
                "content-disposition",
                &format!("attachment; filename=\"{id}-synthetic.json\""),
            ),
        ],
        body.to_string(),
    )
        .into_response())
}

pub async fn get_decision(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let (run, trace) = id
        .split_once(':')
        .ok_or_else(|| ApiError::bad("invalid_id", "Decision ids look like <runId>:<traceId>"))?;
    if run.starts_with("ps_") {
        let sess = st
            .paper
            .lock()
            .unwrap()
            .get(run)
            .cloned()
            .ok_or_else(|| ApiError::not_found("session"))?;
        let s = sess.lock().unwrap();
        if s.workspace != ws.0 {
            return Err(ApiError::not_found("session"));
        }
        let t = s
            .engine
            .traces()
            .iter()
            .find(|t| t.id == trace)
            .cloned()
            .ok_or_else(|| ApiError::not_found("decision"))?;
        return Ok(Json(
            json!({"decision": t, "source": "paper", "runId": run}),
        ));
    }
    let v = job_for(&st, &ws.0, run, "backtest")?;
    let t = v["result"]["traces"]
        .as_array()
        .and_then(|a| a.iter().find(|t| t["id"] == trace))
        .cloned()
        .ok_or_else(|| ApiError::not_found("decision"))?;
    Ok(Json(
        json!({"decision": t, "source": "backtest", "runId": run}),
    ))
}

// ---------------------------------------------------------------- experiments

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExperimentBody {
    strategy_id: String,
    version: u32,
    params: Vec<studio_engine::optimize::ParamRange>,
    #[serde(default)]
    objective: Option<String>,
    #[serde(default)]
    train_bps: Option<u32>,
    #[serde(default)]
    validation_bps: Option<u32>,
    #[serde(default)]
    capital_sol: Option<String>,
    #[serde(default)]
    cost_profile_id: Option<String>,
}

pub async fn create_experiment(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Json(b): Json<ExperimentBody>,
) -> ApiResult<Json<Value>> {
    let (rec, v) = strategy_version(&st, &ws.0, &b.strategy_id, b.version)?;
    let cfg = run_config(b.capital_sol.as_deref(), b.cost_profile_id.clone(), None)?;
    let req = ExperimentRequest {
        base: v.doc.clone(),
        params: b.params,
        objective: b.objective.unwrap_or_else(|| "return_over_drawdown".into()),
        run: Some(cfg),
        train_bps: b.train_bps.unwrap_or(5_000),
        validation_bps: b.validation_bps.unwrap_or(2_500),
    };
    let id = st.store.lock().unwrap().next_id("exp");
    let progress = Arc::new(AtomicU64::new(0));
    let summary = json!({"strategyId": rec.id, "strategyName": v.doc.name, "version": v.version, "hash": v.hash, "objective": req.objective, "createdMs": now_ms(), "params": req.params, "status": "running"});
    st.jobs.lock().unwrap().insert(
        id.clone(),
        Job {
            id: id.clone(),
            workspace: ws.0.clone(),
            kind: "experiment".into(),
            status: "running".into(),
            created_ms: now_ms(),
            progress: progress.clone(),
            total: 1,
            cancel: Arc::new(AtomicBool::new(false)),
            summary,
            result: None,
            error: None,
        },
    );
    st.store.lock().unwrap().audit(
        &ws.0,
        "experiment.create",
        &id,
        format!("{} v{}", rec.id, v.version),
    );
    let st2 = st.clone();
    let id2 = id.clone();
    tokio::task::spawn_blocking(move || {
        let r = run_experiment(st2.ds.clone(), &req);
        let mut jobs = st2.jobs.lock().unwrap();
        let job = jobs.get_mut(&id2).expect("job");
        progress.store(1, Ordering::Relaxed);
        match r {
            Ok(res) => {
                let value = serde_json::to_value(&res).unwrap_or(Value::Null);
                job.status = "completed".into();
                if let Some(o) = job.summary.as_object_mut() {
                    o.insert("status".into(), json!("completed"));
                    o.insert("candidates".into(), json!(res.candidates.len()));
                    o.insert("selectedId".into(), json!(res.selected_id));
                }
                let mut s = st2.store.lock().unwrap();
                s.save_run_result(&id2, &value);
                let _ = s.commit(Record::Run {
                    id: id2.clone(),
                    workspace: job.workspace.clone(),
                    kind: "experiment".into(),
                    meta: job.summary.clone(),
                });
                job.result = Some(Arc::new(value));
            }
            Err(e) => {
                job.status = "failed".into();
                job.error = Some(e);
            }
        }
    });
    Ok(Json(json!({"id": id})))
}

pub async fn list_experiments(State(st): State<St>, Extension(ws): Extension<Ws>) -> Json<Value> {
    let jobs = st.jobs.lock().unwrap();
    let mut list: Vec<Value> = jobs
        .values()
        .filter(|j| j.workspace == ws.0 && j.kind == "experiment")
        .map(|j| j.view(false))
        .collect();
    list.sort_by(|a, b| b["id"].as_str().cmp(&a["id"].as_str()));
    Json(json!({"experiments": list}))
}

pub async fn get_experiment(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    Ok(Json(job_for(&st, &ws.0, &id, "experiment")?))
}

// ---------------------------------------------------------------- deployments

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RehearseBody {
    strategy_id: String,
    version: u32,
    budget_sol: String,
    #[serde(default)]
    expires_in_hours: Option<u32>,
    #[serde(default)]
    acknowledge_losses: bool,
}

pub async fn rehearse(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Json(b): Json<RehearseBody>,
) -> ApiResult<Json<Value>> {
    if !b.acknowledge_losses {
        return Err(ApiError::bad(
            "acknowledgement_required",
            "Confirm that you understand losses are possible, even in a rehearsal review.",
        ));
    }
    let (rec, v) = strategy_version(&st, &ws.0, &b.strategy_id, b.version)?;
    let budget = parse_decimal_to_atomic(&b.budget_sol, QUOTE_DECIMALS)
        .filter(|a| *a > 0)
        .ok_or_else(|| ApiError::bad("invalid_budget", "Budget must be a positive SOL amount."))?;
    let c = compile(&v.doc, &compile_ctx())
        .map_err(|_| ApiError::bad("invalid_strategy", "Version no longer compiles"))?;
    let (has_backtest, has_paper) = {
        let jobs = st.jobs.lock().unwrap();
        let bt = jobs.values().any(|j| {
            j.workspace == ws.0
                && j.kind == "backtest"
                && j.summary["hash"] == json!(v.hash)
                && j.status == "completed"
        });
        let paper = st.paper.lock().unwrap().values().any(|p| {
            let p = p.lock().unwrap();
            p.workspace == ws.0 && p.hash == v.hash
        });
        (bt, paper)
    };
    let emergency = st.store.lock().unwrap().emergency(&ws.0);
    let policy = studio_risk::RiskPolicy::account_default(budget);
    let checks = vec![
        json!({"name": "Strategy revision validated and immutable", "status": "pass", "detail": v.hash}),
        json!({"name": "Historical replay of this exact revision", "status": if has_backtest {"pass"} else {"warn"}, "detail": if has_backtest {"Completed backtest found"} else {"No completed backtest for this hash"}}),
        json!({"name": "Paper session of this exact revision", "status": if has_paper {"pass"} else {"warn"}, "detail": if has_paper {"Demo replay session found"} else {"No paper session for this hash"}}),
        json!({"name": "Workspace emergency stop", "status": if emergency {"fail"} else {"pass"}, "detail": if emergency {"Engaged — rehearsal recorded, nothing could run"} else {"Not engaged"}}),
        json!({"name": "Wallet connection", "status": "simulated", "detail": "Mock read-only wallet; no keys, no signing authority"}),
        json!({"name": "Signer", "status": "simulated", "detail": "Mock signer: refuses live mode unconditionally"}),
        json!({"name": "Live execution adapter", "status": "unavailable", "detail": "Not implemented in this build; live activation is disabled"}),
        json!({"name": "Independent security, legal and operational review", "status": "not_started", "detail": "Required before any real-money pilot"}),
    ];
    let mut s = st.store.lock().unwrap();
    let id = s.next_id("dep");
    let expiry_h = b.expires_in_hours.unwrap_or(24).clamp(1, 720);
    let rehearsal = json!({
        "strategyName": v.doc.name, "account": "virtual:demo-account (no real funds)",
        "budgetAtomic": budget.to_string(), "riskPolicy": policy, "allowedVenues": v.doc.universe.venues,
        "limits": v.doc.limits, "sizing": v.doc.sizing, "exits": v.doc.exits, "costProfile": v.doc.cost_profile_id,
        "expiresInHours": expiry_h, "rules": c.rules, "policyLines": c.policy_lines,
        "checks": checks,
        "simulatorLimitations": ["Synthetic fixture data", "Constant-product approximation of venue execution", "No MEV, competition or real network conditions"],
        "stopOptions": ["Pause new entries", "Stop strategy", "Emergency stop workspace", "Request closure (separate review)"],
        "outcome": "Rehearsal only. No wallet was connected, nothing was signed and no transaction was created.",
    });
    let rec_d = DeploymentRec {
        id: id.clone(),
        workspace: ws.0.clone(),
        strategy_id: rec.id.clone(),
        version: v.version,
        hash: v.hash.clone(),
        created_ms: now_ms(),
        status: "rehearsed".into(),
        rehearsal,
    };
    s.commit(Record::Deployment { rec: rec_d.clone() })
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "storage", e.to_string()))?;
    s.audit(
        &ws.0,
        "deployment.rehearse",
        &id,
        format!("{} v{}", rec.id, v.version),
    );
    Ok(Json(json!({"deployment": rec_d})))
}

pub async fn list_deployments(State(st): State<St>, Extension(ws): Extension<Ws>) -> Json<Value> {
    let s = st.store.lock().unwrap();
    let mut list: Vec<&DeploymentRec> = s
        .deployments
        .values()
        .filter(|d| d.workspace == ws.0)
        .collect();
    list.reverse();
    Json(json!({"deployments": list, "liveTradingEnabled": false}))
}

pub async fn activate(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let mut s = st.store.lock().unwrap();
    if !s
        .deployments
        .get(&id)
        .map(|d| d.workspace == ws.0)
        .unwrap_or(false)
    {
        return Err(ApiError::not_found("deployment"));
    }
    s.audit(
        &ws.0,
        "deployment.activate_refused",
        &id,
        "live_trading_disabled",
    );
    Err(ApiError::new(StatusCode::FORBIDDEN, "live_trading_disabled", "Live trading is disabled in this build. No live adapter, signer or authorization path exists; production gates have not been passed."))
}

pub async fn stop_deployment(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let mut s = st.store.lock().unwrap();
    if !s
        .deployments
        .get(&id)
        .map(|d| d.workspace == ws.0)
        .unwrap_or(false)
    {
        return Err(ApiError::not_found("deployment"));
    }
    s.commit(Record::DeploymentStatus {
        id: id.clone(),
        status: "stopped".into(),
        t_ms: now_ms(),
    })
    .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "storage", e.to_string()))?;
    s.audit(&ws.0, "deployment.stop", &id, "stopped");
    Ok(Json(json!({"id": id, "status": "stopped"})))
}

// ---------------------------------------------------------------- stop controls

#[derive(Deserialize)]
pub struct StopBody {
    engaged: bool,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    confirm: bool,
}

pub async fn stop_state(State(st): State<St>, Extension(ws): Extension<Ws>) -> Json<Value> {
    let s = st.store.lock().unwrap();
    Json(json!({"emergencyStop": s.emergency(&ws.0)}))
}

pub async fn emergency_stop(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Json(b): Json<StopBody>,
) -> ApiResult<Json<Value>> {
    if !b.engaged && !b.confirm {
        return Err(ApiError::bad(
            "confirmation_required",
            "Releasing the emergency stop requires explicit confirmation.",
        ));
    }
    {
        let mut s = st.store.lock().unwrap();
        s.commit(Record::EmergencyStop {
            workspace: ws.0.clone(),
            engaged: b.engaged,
            t_ms: now_ms(),
            reason: b
                .reason
                .clone()
                .unwrap_or_default()
                .chars()
                .take(300)
                .collect(),
        })
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "storage", e.to_string()))?;
        s.audit(
            &ws.0,
            if b.engaged {
                "emergency_stop.engage"
            } else {
                "emergency_stop.release"
            },
            "workspace",
            b.reason.unwrap_or_default(),
        );
    }
    let mut affected = 0;
    for p in st.paper.lock().unwrap().values() {
        let mut p = p.lock().unwrap();
        if p.workspace == ws.0 {
            p.engine.risk.stop.emergency = b.engaged;
            affected += 1;
        }
    }
    Ok(Json(
        json!({"emergencyStop": b.engaged, "sessionsAffected": affected, "note": if b.engaged {"New order creation and signing are blocked across this workspace. Simulated orders already submitted may still settle."} else {"Emergency stop released. Paused or stopped sessions stay as they are."}}),
    ))
}

// ---------------------------------------------------------------- read models

#[derive(Deserialize)]
pub struct OrdersQuery {
    source: Option<String>,
    id: Option<String>,
}

pub async fn orders(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Query(q): Query<OrdersQuery>,
) -> ApiResult<Json<Value>> {
    let mut out: Vec<Value> = vec![];
    if q.source.as_deref() != Some("backtest") {
        for (id, p) in st.paper.lock().unwrap().iter() {
            if q.id.as_ref().map(|x| x != id).unwrap_or(false) {
                continue;
            }
            let p = p.lock().unwrap();
            if p.workspace != ws.0 {
                continue;
            }
            for o in p.engine.recent_orders(500) {
                let mut v = serde_json::to_value(&o).unwrap_or_default();
                v["source"] = json!("paper");
                v["runId"] = json!(id);
                v["runName"] = json!(p.name);
                out.push(v);
            }
        }
    }
    if q.source.as_deref() != Some("paper") {
        let ids: Vec<String> = st
            .jobs
            .lock()
            .unwrap()
            .values()
            .filter(|j| j.workspace == ws.0 && j.kind == "backtest" && j.status == "completed")
            .map(|j| j.id.clone())
            .collect();
        let ids: Vec<String> = match &q.id {
            Some(x) => ids.into_iter().filter(|i| i == x).collect(),
            None => {
                let mut v = ids;
                v.sort();
                v.into_iter().rev().take(1).collect()
            }
        };
        for id in ids {
            let v = job_for(&st, &ws.0, &id, "backtest")?;
            if let Some(arr) = v["result"]["orders"].as_array() {
                for o in arr.iter().rev().take(500) {
                    let mut o = o.clone();
                    o["source"] = json!("backtest");
                    o["runId"] = json!(id);
                    o["runName"] = v["summary"]["strategyName"].clone();
                    out.push(o);
                }
            }
        }
    }
    Ok(Json(json!({"orders": out, "simulated": true})))
}

pub async fn portfolio(State(st): State<St>, Extension(ws): Extension<Ws>) -> Json<Value> {
    let mut sessions = vec![];
    let mut live_paper = vec![];
    for (id, p) in st.paper.lock().unwrap().iter() {
        let p = p.lock().unwrap();
        if p.workspace != ws.0 {
            continue;
        }
        let is_live = p.live.is_some();
        let (cash, reserved) = p.engine.cash_atomic();
        let positions = p.engine.positions();
        let pos_value: u128 = positions.iter().map(|x| x.mark_value_atomic).sum();
        let target = if is_live {
            &mut live_paper
        } else {
            &mut sessions
        };
        target.push(json!({
            "id": id, "name": p.name, "status": p.status, "modeLabel": if is_live { "Live paper" } else { "Demo replay" },
            "cashAtomic": cash.to_string(), "reservedAtomic": reserved.to_string(),
            "positionsValueAtomic": pos_value.to_string(), "equityAtomic": (cash + reserved + pos_value).to_string(),
            "positions": positions, "exposureAtomic": p.engine.risk.exposure().to_string(),
            "replayClockMs": p.engine.now,
        }));
    }
    Json(
        json!({"demo": sessions, "paper": live_paper, "paperAvailable": st.live().is_some(), "live": {"available": false, "reason": "Live trading is disabled in this build."}, "note": "Virtual balances only. Paper accounts are isolated per session and never touch real funds."}),
    )
}

pub async fn model_evals(State(st): State<St>) -> Json<Value> {
    Json(json!({"report": st.evals, "routing": [
        {"profile": "deep", "label": "Deep research", "modelId": st.cfg.model.opus, "use": "Complex or ambiguous intent, critique, experiment design"},
        {"profile": "balanced", "label": "Balanced", "modelId": st.cfg.model.sonnet, "use": "Default structured generation and version edits"},
        {"profile": "fast", "label": "Fast", "modelId": st.cfg.model.haiku, "use": "Routing, extraction, short explanations"},
    ], "provider": st.cfg.model.provider, "realProviderStatus": studio_ai::AnthropicProvider::UNAVAILABLE}))
}

pub async fn operations(State(st): State<St>, Extension(ws): Extension<Ws>) -> Json<Value> {
    let mut events = 0u64;
    let mut blocks = 0u64;
    let mut latency = Value::Null;
    let mut gap_active: Vec<String> = vec![];
    let mut sessions = vec![];
    for (id, p) in st.paper.lock().unwrap().iter() {
        let p = p.lock().unwrap();
        if p.workspace != ws.0 {
            continue;
        }
        events += p.engine.counters.events;
        blocks += p.engine.counters.risk_blocks;
        gap_active.extend(p.engine.venue_gap_active());
        latency = serde_json::to_value(p.engine.latency()).unwrap_or_default();
        sessions.push(json!({"id": id, "status": p.status, "events": p.engine.counters.events, "replayClockMs": p.engine.now, "lagEvents": st.ds.events.len().saturating_sub(p.cursor)}));
    }
    let jobs = st.jobs.lock().unwrap();
    let running = jobs
        .values()
        .filter(|j| j.workspace == ws.0 && j.status == "running")
        .count();
    let completed = jobs
        .values()
        .filter(|j| j.workspace == ws.0 && j.status == "completed")
        .count();
    drop(jobs);
    let bench: Value = std::fs::read("docs/bench/latest.json")
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    let emergency = st.store.lock().unwrap().emergency(&ws.0);
    let mut alerts = vec![];
    if emergency {
        alerts.push(
            json!({"level": "critical", "message": "Emergency stop engaged for this workspace"}),
        );
    }
    for v in &gap_active {
        alerts.push(json!({"level": "warning", "message": format!("Feed gap active on {v}: new entries blocked")}));
    }
    Json(json!({
        "uptimeMs": st.started.elapsed().as_millis() as u64,
        "engineVersion": ENGINE_VERSION,
        "dataset": {"id": st.ds.manifest.id, "hash": st.ds.manifest.hash, "events": st.ds.events.len(), "missingIntervals": st.ds.manifest.missing_intervals},
        "health": [
            {"component": "Market data", "status": if gap_active.is_empty() {"ok"} else {"warn"}, "detail": "Fixture replay source (synthetic)"},
            {"component": "Execution engine", "status": "ok", "detail": "Deterministic engine, simulated execution only"},
            {"component": "Risk engine", "status": if emergency {"warn"} else {"ok"}, "detail": if emergency {"Emergency stop engaged"} else {"Active; veto on every intent"}},
            {"component": "Signer", "status": "ok", "detail": "Mock signer; live mode refused"},
            {"component": "Model service", "status": "ok", "detail": "MockModelProvider (no external calls)"},
            {"component": "Storage", "status": "ok", "detail": if st.cfg.data_dir.is_some() {"Append-only JSONL journal (fsync per record)"} else {"In-memory"}},
        ],
        "paperSessions": sessions,
        "eventsProcessed": events,
        "riskBlocks": blocks,
        "jobs": {"running": running, "completed": completed},
        "apiRequests": st.requests.load(Ordering::Relaxed),
        "assistantRequests": st.assistant_requests.load(Ordering::Relaxed),
        "sessionLatency": latency,
        "bench": bench,
        "alerts": alerts,
        "emergencyStop": emergency,
    }))
}

pub async fn audit(State(st): State<St>, Extension(ws): Extension<Ws>) -> Json<Value> {
    let s = st.store.lock().unwrap();
    let list: Vec<&AuditEvent> = s
        .audit
        .iter()
        .rev()
        .filter(|a| a.workspace == ws.0)
        .take(200)
        .collect();
    Json(json!({"events": list}))
}
