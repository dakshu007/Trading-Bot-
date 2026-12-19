//! Paper sessions. Two sources share the *same* engine used by backtests:
//! - **Demo replay**: replays the recorded synthetic fixture, paced by a
//!   virtual clock. Labelled "Demo replay" everywhere.
//! - **Live paper** (opt-in, `MARKET_DATA_PROVIDER=geckoterminal`): real
//!   Solana trades polled from GeckoTerminal drive the engine in wall-clock
//!   time; fills are simulated against estimated reserves and funds are
//!   virtual. Labelled "Live paper" with its source and lag. See `live.rs`.

use crate::routes::run_config;
use crate::*;
use axum::extract::Path;
use axum::Extension;
use serde::Deserialize;
use serde_json::{json, Value};
use studio_domain::Mode;
use studio_engine::Engine;
use studio_strategy::{compile, CompileContext};

pub const SPEEDS: [u32; 5] = [10, 30, 60, 120, 600];
const TICK_MS: u64 = 100;

pub struct PaperSession {
    pub id: String,
    pub workspace: String,
    pub name: String,
    pub strategy_id: String,
    pub strategy_name: String,
    pub version: u32,
    pub hash: String,
    pub created_ms: u64,
    pub status: String,
    pub speed: u32,
    pub engine: Engine,
    pub cursor: usize,
    pub virtual_now: u64,
    pub log: Vec<Value>,
    /// Present for live-paper sessions only.
    pub live: Option<crate::live::LiveFeedState>,
}

impl PaperSession {
    pub fn advance(&mut self, ds: &Dataset, virt_ms: u64) {
        if self.live.is_some() {
            return;
        }
        if self.status != "running" && self.status != "paused" {
            return;
        }
        let target = self.virtual_now + virt_ms;
        while self.cursor < ds.events.len() && ds.events[self.cursor].receipt_time_ms < target {
            if !self.engine.step(&ds.events[self.cursor]) {
                self.cursor = ds.events.len();
                break;
            }
            self.cursor += 1;
        }
        self.virtual_now = target;
        if self.cursor >= ds.events.len() || target >= self.engine.end_ms() {
            self.engine.finish();
            self.status = "completed".into();
            self.push_log(
                "completed",
                "Fixture replay reached the end of the recorded data.",
            );
        }
    }

    pub fn push_log(&mut self, kind: &str, msg: &str) {
        self.log.push(
            json!({"tMs": now_ms(), "replayMs": self.virtual_now, "kind": kind, "message": msg}),
        );
        if self.log.len() > 200 {
            self.log.remove(0);
        }
    }

    pub fn snapshot(&self, detail: bool) -> Value {
        let ds = self.engine.dataset().clone();
        let (cash, reserved) = self.engine.cash_atomic();
        let positions = self.engine.positions();
        let pos_value: u128 = positions.iter().map(|p| p.mark_value_atomic).sum();
        let stop = &self.engine.risk.stop;
        let total = (self.engine.end_ms() - self.engine.start_ms()).max(1);
        let mut v = json!({
            "id": self.id, "name": self.name, "strategyId": self.strategy_id, "strategyName": self.strategy_name,
            "version": self.version, "hash": self.hash, "createdMs": self.created_ms, "status": self.status, "speed": self.speed,
            "modeLabel": "Demo replay",
            "source": {"kind": "fixture_replay", "label": "Recorded synthetic fixture", "datasetId": ds.manifest.id, "replayClockMs": self.engine.now.max(self.virtual_now.min(self.engine.end_ms())), "lastEventMs": self.engine.now},
            "progress": ((self.virtual_now.saturating_sub(self.engine.start_ms())) as f64 / total as f64).min(1.0),
            "warmupEndMs": self.engine.warmup_end(),
            "account": {"initialAtomic": self.engine.cfg.initial_capital_atomic.to_string(), "cashAtomic": cash.to_string(), "reservedAtomic": reserved.to_string(), "positionsValueAtomic": pos_value.to_string(), "equityAtomic": (cash + reserved + pos_value).to_string(), "virtual": true},
            "positions": positions,
            "stop": {"entriesPaused": stop.entries_paused, "strategyStopped": stop.strategy_stopped, "emergency": stop.emergency},
            "feedGaps": self.engine.venue_gap_active(),
            "counters": self.engine.counters,
            "metrics": self.engine.metrics_now(),
        });
        if let Some(l) = &self.live {
            v["modeLabel"] = json!("Live paper");
            v["source"] = l.source_json(&self.engine);
            v["progress"] = json!(((now_ms().saturating_sub(self.engine.start_ms())) as f64
                / total as f64)
                .min(1.0));
        }
        if detail {
            v["orders"] = serde_json::to_value(self.engine.recent_orders(60)).unwrap_or_default();
            v["traces"] = serde_json::to_value(self.engine.last_traces(80)).unwrap_or_default();
            let eq = self.engine.equity();
            let step = (eq.len() / 240).max(1);
            v["equity"] = serde_json::to_value(eq.iter().step_by(step).collect::<Vec<_>>())
                .unwrap_or_default();
            v["trades"] = serde_json::to_value(
                self.engine
                    .trades()
                    .iter()
                    .rev()
                    .take(50)
                    .collect::<Vec<_>>(),
            )
            .unwrap_or_default();
            v["log"] = json!(self.log.iter().rev().take(40).collect::<Vec<_>>());
            v["ledger"] = json!({"balances": self.engine.ledger_balances(), "headHash": self.engine.ledger_head()});
            v["latency"] = serde_json::to_value(self.engine.latency()).unwrap_or_default();
        }
        v
    }
}

/// Background pacer: advances every running session's virtual clock.
pub fn spawn_pacer(st: St) {
    tokio::spawn(async move {
        let mut iv = tokio::time::interval(std::time::Duration::from_millis(TICK_MS));
        loop {
            iv.tick().await;
            let sessions: Vec<_> = st.paper.lock().unwrap().values().cloned().collect();
            for s in sessions {
                let ds = st.ds.clone();
                let mut s = s.lock().unwrap();
                if s.live.is_some() {
                    crate::live::tick_session(&mut s, now_ms());
                } else if s.status == "running" || s.status == "paused" {
                    let speed = s.speed as u64;
                    s.advance(&ds, TICK_MS * speed);
                }
            }
        }
    });
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateBody {
    strategy_id: String,
    version: u32,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    capital_sol: Option<String>,
    #[serde(default)]
    speed: Option<u32>,
    #[serde(default)]
    cost_profile_id: Option<String>,
    /// "fixture" (default) or "live".
    #[serde(default)]
    source: Option<String>,
    /// Live only: pool addresses to watch (1-5).
    #[serde(default)]
    pools: Vec<String>,
}

pub async fn create(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Json(b): Json<CreateBody>,
) -> ApiResult<Json<Value>> {
    let (strategy_name, v) = {
        let s = st.store.lock().unwrap();
        let rec = s
            .strategies
            .get(&b.strategy_id)
            .filter(|x| x.workspace == ws.0)
            .ok_or_else(|| ApiError::not_found("strategy"))?;
        let v = rec
            .versions
            .iter()
            .find(|v| v.version == b.version)
            .cloned()
            .ok_or_else(|| ApiError::not_found("version"))?;
        (rec.name.clone(), v)
    };
    let active = st
        .paper
        .lock()
        .unwrap()
        .values()
        .filter(|p| {
            let p = p.lock().unwrap();
            p.workspace == ws.0 && (p.status == "running" || p.status == "paused")
        })
        .count();
    let live_source = b.source.as_deref() == Some("live");
    if !live_source && b.source.as_deref().is_some_and(|x| x != "fixture") {
        return Err(ApiError::bad(
            "unknown_source",
            "source must be \"fixture\" or \"live\".",
        ));
    }
    if active >= 8 {
        return Err(ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "too_many_sessions",
            "At most 8 active demo sessions per workspace. Stop one first.",
        ));
    }
    let mut cfg = run_config(b.capital_sol.as_deref(), b.cost_profile_id.clone(), None)?;
    if live_source {
        return crate::live::create_live_session(&st, &ws, strategy_name, v, cfg, b.name, b.pools)
            .await;
    }
    cfg.mode = Mode::DemoReplay;
    cfg.max_traces = 4_000;
    let compiled = compile(&v.doc, &CompileContext::default())
        .map_err(|_| ApiError::bad("invalid_strategy", "Version no longer compiles"))?;
    let mut engine = Engine::new(st.ds.clone(), compiled, cfg)
        .map_err(|e| ApiError::bad("engine_refused", e))?;
    let emergency = st.store.lock().unwrap().emergency(&ws.0);
    engine.risk.stop.emergency = emergency;
    let speed = b.speed.filter(|s| SPEEDS.contains(s)).unwrap_or(60);
    let id = st.store.lock().unwrap().next_id("ps");
    let start = engine.start_ms();
    let name = b
        .name
        .map(|n| n.trim().chars().take(80).collect::<String>())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| format!("{} · v{}", strategy_name, v.version));
    let mut sess = PaperSession {
        id: id.clone(),
        workspace: ws.0.clone(),
        name,
        strategy_id: b.strategy_id.clone(),
        strategy_name,
        version: v.version,
        hash: v.hash.clone(),
        created_ms: now_ms(),
        status: "running".into(),
        speed,
        engine,
        cursor: 0,
        virtual_now: start,
        log: vec![],
        live: None,
    };
    sess.push_log(
        "started",
        &format!("Demo replay started at {speed}× speed with virtual funds."),
    );
    if emergency {
        sess.push_log(
            "emergency",
            "Workspace emergency stop is engaged: no new orders will be created.",
        );
    }
    st.store.lock().unwrap().audit(
        &ws.0,
        "paper.create",
        &id,
        format!("{} v{}", b.strategy_id, v.version),
    );
    let snap = sess.snapshot(false);
    st.paper
        .lock()
        .unwrap()
        .insert(id, Arc::new(Mutex::new(sess)));
    Ok(Json(json!({"session": snap})))
}

pub async fn list(State(st): State<St>, Extension(ws): Extension<Ws>) -> Json<Value> {
    let mut out: Vec<Value> = st
        .paper
        .lock()
        .unwrap()
        .values()
        .filter_map(|p| {
            let p = p.lock().unwrap();
            (p.workspace == ws.0).then(|| p.snapshot(false))
        })
        .collect();
    out.sort_by(|a, b| b["id"].as_str().cmp(&a["id"].as_str()));
    Json(json!({"sessions": out}))
}

fn owned(st: &St, ws: &str, id: &str) -> ApiResult<Arc<Mutex<PaperSession>>> {
    let s = st
        .paper
        .lock()
        .unwrap()
        .get(id)
        .cloned()
        .ok_or_else(|| ApiError::not_found("session"))?;
    if s.lock().unwrap().workspace != ws {
        return Err(ApiError::not_found("session"));
    }
    Ok(s)
}

pub async fn get(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let s = owned(&st, &ws.0, &id)?;
    let s = s.lock().unwrap();
    Ok(Json(json!({"session": s.snapshot(true)})))
}

#[derive(Deserialize)]
pub struct ActionBody {
    action: String,
    #[serde(default)]
    speed: Option<u32>,
}

pub async fn action(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Path(id): Path<String>,
    Json(b): Json<ActionBody>,
) -> ApiResult<Json<Value>> {
    let s = owned(&st, &ws.0, &id)?;
    let emergency = st.store.lock().unwrap().emergency(&ws.0);
    let mut s = s.lock().unwrap();
    let done = s.status == "stopped" || s.status == "completed";
    let msg: String = match b.action.as_str() {
        "pause_entries" => {
            if done {
                return Err(ApiError::new(
                    StatusCode::CONFLICT,
                    "session_finished",
                    "Session has finished.",
                ));
            }
            s.engine.risk.stop.entries_paused = true;
            s.status = "paused".into();
            "New entries paused. Protective exits continue.".into()
        }
        "resume" => {
            if done {
                return Err(ApiError::new(
                    StatusCode::CONFLICT,
                    "session_finished",
                    "A stopped session cannot resume. Start a new session.",
                ));
            }
            if emergency {
                return Err(ApiError::new(
                    StatusCode::CONFLICT,
                    "emergency_stop_engaged",
                    "Release the workspace emergency stop first.",
                ));
            }
            s.engine.risk.stop.entries_paused = false;
            s.status = "running".into();
            "Entries resumed.".into()
        }
        "stop" => {
            if done {
                return Err(ApiError::new(
                    StatusCode::CONFLICT,
                    "session_finished",
                    "Session has already finished.",
                ));
            }
            s.engine.risk.stop.strategy_stopped = true;
            s.engine.finish();
            s.status = "stopped".into();
            let open = s.engine.positions().len();
            if open > 0 {
                format!("Strategy stopped. {open} virtual position(s) remain open and are marked, not liquidated.")
            } else {
                "Strategy stopped. No open positions.".into()
            }
        }
        "request_closure" => {
            if done {
                return Err(ApiError::new(
                    StatusCode::CONFLICT,
                    "session_finished",
                    "Session has finished; closure is no longer possible.",
                ));
            }
            let n = s.engine.request_closure();
            if n == 0 {
                "No open positions to close.".into()
            } else {
                format!("Simulated closure requested for {n} position(s); fills depend on simulated quotes and may fail.")
            }
        }
        "set_speed" if s.live.is_some() => {
            return Err(ApiError::bad(
                "invalid_action",
                "Live paper runs in real time; speed cannot be changed.",
            ))
        }
        "set_speed" => {
            let sp = b.speed.filter(|x| SPEEDS.contains(x)).ok_or_else(|| {
                ApiError::bad(
                    "invalid_speed",
                    "Speed must be one of 10, 30, 60, 120, 600.",
                )
            })?;
            s.speed = sp;
            format!("Replay speed set to {sp}×.")
        }
        _ => {
            return Err(ApiError::bad(
                "unknown_action",
                "Allowed actions: pause_entries, resume, stop, request_closure, set_speed",
            ))
        }
    };
    let kind = b.action.clone();
    s.push_log(&kind, &msg);
    st.store
        .lock()
        .unwrap()
        .audit(&ws.0, &format!("paper.{kind}"), &id, msg.clone());
    Ok(Json(json!({"message": msg, "session": s.snapshot(false)})))
}
