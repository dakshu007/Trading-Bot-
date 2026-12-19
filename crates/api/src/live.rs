//! Opt-in external integrations, all off by default:
//!
//! - **Live market data** (`MARKET_DATA_PROVIDER=geckoterminal`): a shared,
//!   rate-limited poller fetches real Solana trades from GeckoTerminal and
//!   feeds them, normalized, into live-paper sessions. Fills are simulated
//!   and funds are virtual. Nothing is ever submitted anywhere.
//! - **Read-only Solana RPC** (`SOLANA_RPC_URL`): network status and a
//!   wallet watch for any public address. No keys, no signing.
//! - **Devnet sandbox signer** (`SIGNER_PROVIDER=devnet-sandbox`): a real
//!   sign → submit → confirm rehearsal of a memo-only transaction on Solana
//!   devnet. Refuses any other cluster by genesis hash.
//!
//! None of this is on the engine's hot path; the engine only sees
//! normalized `MarketEvent`s pushed into it under the session lock.

use crate::paper::PaperSession;
use crate::routes::{owned_strategy, validated};
use crate::*;
use axum::extract::{Path, Query};
use axum::Extension;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::atomic::AtomicBool;
use studio_adapters::gecko::GeckoClient;
use studio_adapters::signer::{DevnetSigner, Gate, RehearsalRecord};
use studio_adapters::solana::{Cluster, SolanaRpc};
use studio_adapters::{is_solana_address, AdapterError};
use studio_domain::*;
use studio_engine::{Engine, RunConfig};
use studio_market_data::live::{self as ml, LivePool, PoolFeed};
use studio_strategy::{compile, CompileContext};

/// Every Nth poll re-anchors reserve estimates from pool snapshots.
const REANCHOR_EVERY: u64 = 15;
const MAX_POOLS_PER_SESSION: usize = 3;
const MAX_LIVE_POOLS_TOTAL: usize = 6;
const MAX_LIVE_SESSIONS: usize = 3;
const SESSION_HOURS: u64 = 24;
/// No successful poll for this long → feed marked degraded, entries frozen.
const STALE_AFTER_MS: u64 = 180_000;
const EXPLORER_CACHE_MS: u64 = 60_000;

pub struct LiveHub {
    pub gecko: GeckoClient,
    pub explorer: Mutex<Option<(u64, Vec<LivePool>)>>,
    pub status: Mutex<HubStatus>,
    /// Set after a provider 429: the poller pauses until this time.
    pub backoff_until_ms: std::sync::atomic::AtomicU64,
}

#[derive(Default, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HubStatus {
    pub polls: u64,
    pub errors: u64,
    pub last_ok_ms: Option<u64>,
    pub last_error: Option<String>,
    pub last_error_ms: Option<u64>,
}

impl LiveHub {
    pub fn new(gecko: GeckoClient) -> Self {
        LiveHub {
            gecko,
            explorer: Mutex::new(None),
            status: Mutex::new(Default::default()),
            backoff_until_ms: Default::default(),
        }
    }

    /// Trades-poll cadence: about 75% of the request budget, never faster than every 2.5 s.
    pub fn poll_every_ms(&self) -> u64 {
        (60_000 * 4 / (self.gecko.limiter.max().max(1) as u64 * 3)).max(2_500)
    }

    fn ok(&self) {
        let mut s = self.status.lock().unwrap();
        s.polls += 1;
        s.last_ok_ms = Some(now_ms());
    }
    fn err(&self, e: &AdapterError) {
        if let AdapterError::ProviderRateLimited { retry_after_ms } = e {
            self.backoff_until_ms.store(
                now_ms() + retry_after_ms,
                std::sync::atomic::Ordering::Relaxed,
            );
        }
        let mut s = self.status.lock().unwrap();
        s.errors += 1;
        s.last_error = Some(e.to_string());
        s.last_error_ms = Some(now_ms());
    }
}

pub struct SignerState {
    pub signer: DevnetSigner,
    pub rpc: SolanaRpc,
    pub busy: AtomicBool,
}

/// Per-session live feed state.
pub struct LiveFeedState {
    pub pools: Vec<LivePool>,
    pub feeds: Vec<PoolFeed>,
    pub next_seq: u64,
    pub last_ok_ms: u64,
    pub stale: bool,
    pub gap_open: Vec<bool>,
    pub lag_p50_ms: Option<u64>,
    pub lag_max_ms: Option<u64>,
    pub poll_errors: u64,
    pub last_error: Option<String>,
}

impl LiveFeedState {
    fn seq(&mut self) -> u64 {
        self.next_seq += 1;
        self.next_seq
    }

    pub fn source_json(&self, engine: &Engine) -> Value {
        let now = now_ms();
        let counters: Vec<Value> = self
            .pools
            .iter()
            .zip(&self.feeds)
            .map(|(p, f)| json!({"pool": p.pool_address, "symbol": p.base_symbol, "venue": p.venue, "counters": f.counters}))
            .collect();
        json!({
            "kind": "live_paper",
            "label": ml::SOURCE_LABEL,
            "attribution": ml::ATTRIBUTION,
            "provider": ml::SOURCE_ID,
            "datasetId": engine.dataset().manifest.id,
            "lastPollMs": self.last_ok_ms,
            "dataAgeMs": now.saturating_sub(self.last_ok_ms),
            "stale": self.stale,
            "lagP50Ms": self.lag_p50_ms,
            "lagMaxMs": self.lag_max_ms,
            "pollErrors": self.poll_errors,
            "lastError": self.last_error,
            "reservesEstimated": true,
            "commitment": "unknown (not stated by source)",
            "pools": counters,
            "lastEventMs": engine.now,
            "replayClockMs": engine.now,
        })
    }
}

fn feed_health(
    l: &mut LiveFeedState,
    venue: u16,
    status: FeedStatus,
    detail: &str,
    t: u64,
) -> MarketEvent {
    MarketEvent {
        schema_version: EVENT_SCHEMA_VERSION,
        seq: l.seq(),
        source_id: ml::SOURCE_NUM,
        venue,
        inst: NO_INSTRUMENT,
        source_time_ms: None,
        receipt_time_ms: t,
        slot: 0,
        signature: String::new(),
        ix_index: 0,
        commitment: Commitment::Unknown,
        ordering: OrderingQuality::SlotOnly,
        payload: EventPayload::FeedHealth {
            status,
            detail: detail.into(),
        },
    }
}

fn venues_of(l: &LiveFeedState) -> Vec<u16> {
    let mut v: Vec<u16> = l.feeds.iter().map(|f| f.venue).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// Wall-clock tick from the pacer: settle simulated executions, detect a
/// stale feed, end the session at its interval end.
pub fn tick_session(s: &mut PaperSession, now: u64) {
    if s.status != "running" && s.status != "paused" {
        return;
    }
    let now = now.max(s.engine.now);
    s.engine.advance_clock(now);
    s.virtual_now = s.engine.now;
    let Some(l) = s.live.as_mut() else { return };
    if !l.stale && now.saturating_sub(l.last_ok_ms) > STALE_AFTER_MS {
        l.stale = true;
        let msg = format!(
            "No successful poll for {} s. Feed marked degraded: new entries are frozen and position marks are stale.",
            now.saturating_sub(l.last_ok_ms) / 1000
        );
        let evs: Vec<MarketEvent> = venues_of(l)
            .into_iter()
            .map(|v| feed_health(l, v, FeedStatus::Degraded, "live poll stale", now))
            .collect();
        for ev in evs {
            s.engine.step(&ev);
        }
        s.push_log("feed_stale", &msg);
    }
    if now >= s.engine.end_ms() {
        s.engine.finish();
        s.status = "completed".into();
        s.push_log("completed", "Live paper session reached its 24 h limit.");
    }
}

/// Apply one poll of `pool` to a session.
fn ingest(s: &mut PaperSession, pool: &str, trades: &[ml::GtTrade], bad: usize) {
    if s.status != "running" && s.status != "paused" {
        return;
    }
    let now = now_ms().max(s.engine.now);
    let mut events = Vec::new();
    let mut logs: Vec<(&str, String)> = Vec::new();
    {
        let Some(l) = s.live.as_mut() else { return };
        l.last_ok_ms = now;
        if l.stale {
            l.stale = false;
            for v in venues_of(l) {
                if !l
                    .gap_open
                    .iter()
                    .zip(&l.feeds)
                    .any(|(g, f)| *g && f.venue == v)
                {
                    events.push(feed_health(
                        l,
                        v,
                        FeedStatus::Healthy,
                        "live poll recovered",
                        now,
                    ));
                }
            }
            logs.push((
                "feed_recovered",
                "Polling recovered; entries may resume once data is fresh.".into(),
            ));
        }
        for i in 0..l.pools.len() {
            if l.pools[i].pool_address != pool {
                continue;
            }
            let batch = l.feeds[i].ingest(trades, bad, now);
            let venue = l.feeds[i].venue;
            if batch.possible_gap {
                l.gap_open[i] = true;
                events.push(feed_health(
                    l,
                    venue,
                    FeedStatus::Degraded,
                    "trade page full with no overlap; trades may be missing",
                    now,
                ));
                logs.push(("feed_gap", format!("{}: possible gap (300 new trades without overlap). Entries on this venue are frozen until the next clean poll.", l.pools[i].base_symbol)));
            } else if l.gap_open[i] && !batch.seeded {
                l.gap_open[i] = false;
                events.push(feed_health(
                    l,
                    venue,
                    FeedStatus::Healthy,
                    "trade feed overlap restored",
                    now,
                ));
            }
            if batch.lag_p50_ms.is_some() {
                l.lag_p50_ms = batch.lag_p50_ms;
                l.lag_max_ms = batch.lag_max_ms;
            }
            for mut ev in batch.events {
                ev.seq = l.seq();
                events.push(ev);
            }
        }
    }
    for ev in &events {
        if !s.engine.step(ev) {
            break;
        }
    }
    for (k, m) in logs {
        s.push_log(k, &m);
    }
}

fn reanchor(s: &mut PaperSession, fresh: &[LivePool]) {
    if s.status != "running" && s.status != "paused" {
        return;
    }
    let now = now_ms().max(s.engine.now);
    let mut events = Vec::new();
    if let Some(l) = s.live.as_mut() {
        for i in 0..l.pools.len() {
            let Some(p) = fresh
                .iter()
                .find(|p| p.pool_address == l.pools[i].pool_address)
            else {
                continue;
            };
            let before = l.feeds[i].reserves().1;
            if let Some((b, q)) = l.feeds[i].reanchor(p) {
                let seq = l.seq();
                events.push(MarketEvent {
                    schema_version: EVENT_SCHEMA_VERSION,
                    seq,
                    source_id: ml::SOURCE_NUM,
                    venue: l.feeds[i].venue,
                    inst: l.feeds[i].inst,
                    source_time_ms: None,
                    receipt_time_ms: now,
                    slot: 0,
                    signature: String::new(),
                    ix_index: 0,
                    commitment: Commitment::Unknown,
                    ordering: OrderingQuality::SlotOnly,
                    payload: EventPayload::LiquidityChange {
                        base_reserve_after: b,
                        quote_reserve_after: q,
                        added: q >= before,
                    },
                });
            }
        }
    }
    for ev in &events {
        s.engine.step(ev);
    }
}

fn live_sessions(st: &St) -> Vec<Arc<Mutex<PaperSession>>> {
    st.paper
        .lock()
        .unwrap()
        .values()
        .filter(|p| {
            let p = p.lock().unwrap();
            p.live.is_some() && (p.status == "running" || p.status == "paused")
        })
        .cloned()
        .collect()
}

fn active_pools(sessions: &[Arc<Mutex<PaperSession>>]) -> Vec<String> {
    let mut pools: Vec<String> = sessions
        .iter()
        .flat_map(|s| {
            s.lock()
                .unwrap()
                .live
                .as_ref()
                .map(|l| {
                    l.pools
                        .iter()
                        .map(|p| p.pool_address.clone())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
        .collect();
    pools.sort();
    pools.dedup();
    pools
}

/// Background poller shared by every live session: round-robin trades
/// polling over the union of subscribed pools plus periodic reserve
/// re-anchoring. Network I/O happens outside every lock.
pub fn spawn_poller(st: St) {
    tokio::spawn(async move {
        let (mut rr, mut tick) = (0usize, 0u64);
        loop {
            // The hub is re-read every round: Settings can switch providers or keys at runtime.
            let Some(hub) = st.live() else {
                tokio::time::sleep(std::time::Duration::from_millis(2_000)).await;
                continue;
            };
            tokio::time::sleep(std::time::Duration::from_millis(hub.poll_every_ms())).await;
            if now_ms()
                < hub
                    .backoff_until_ms
                    .load(std::sync::atomic::Ordering::Relaxed)
            {
                continue;
            }
            let sessions = live_sessions(&st);
            if sessions.is_empty() {
                continue;
            }
            let pools = active_pools(&sessions);
            if pools.is_empty() {
                continue;
            }
            tick += 1;
            if tick % REANCHOR_EVERY == 0 {
                match hub.gecko.pools(&pools).await {
                    Ok(doc) => {
                        hub.ok();
                        let fresh = ml::parse_pools(&doc);
                        for s in &sessions {
                            reanchor(&mut s.lock().unwrap(), &fresh);
                        }
                    }
                    Err(e) => hub.err(&e),
                }
                continue;
            }
            let pool = pools[rr % pools.len()].clone();
            rr = rr.wrapping_add(1);
            match hub.gecko.trades(&pool).await {
                Ok(doc) => {
                    hub.ok();
                    let (trades, bad) = ml::parse_trades(&doc);
                    for s in &sessions {
                        ingest(&mut s.lock().unwrap(), &pool, &trades, bad);
                    }
                }
                Err(e) => {
                    hub.err(&e);
                    for s in &sessions {
                        let mut s = s.lock().unwrap();
                        if let Some(l) = s.live.as_mut() {
                            if l.pools.iter().any(|p| p.pool_address == pool) {
                                l.poll_errors += 1;
                                l.last_error = Some(e.to_string());
                            }
                        }
                    }
                }
            }
        }
    });
}

fn require_hub(st: &St) -> ApiResult<Arc<LiveHub>> {
    st.live().ok_or_else(|| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "live_data_unavailable",
            "Live market data is off. Turn it on in Settings → Integrations (or start with pnpm dev:live).",
        )
    })
}

fn adapter_err(e: AdapterError) -> ApiError {
    match e {
        AdapterError::RateLimited { retry_after_ms }
        | AdapterError::ProviderRateLimited { retry_after_ms } => ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "provider_rate_limited",
            format!(
                "Provider rate limit reached; retry in {} s.",
                retry_after_ms.div_ceil(1000)
            ),
        ),
        AdapterError::Invalid(m) => ApiError::bad("invalid_input", m),
        other => ApiError::new(StatusCode::BAD_GATEWAY, "provider_error", other.to_string()),
    }
}

/// Fetch (or reuse) pool snapshots for the given addresses.
async fn fetch_pools(hub: &LiveHub, addrs: &[String]) -> ApiResult<Vec<LivePool>> {
    if let Some((t, cached)) = hub.explorer.lock().unwrap().clone() {
        if now_ms().saturating_sub(t) < EXPLORER_CACHE_MS {
            let hit: Vec<LivePool> = addrs
                .iter()
                .filter_map(|a| cached.iter().find(|p| &p.pool_address == a).cloned())
                .collect();
            if hit.len() == addrs.len() {
                return Ok(hit);
            }
        }
    }
    let doc = hub.gecko.pools(addrs).await.map_err(|e| {
        hub.err(&e);
        adapter_err(e)
    })?;
    hub.ok();
    let pools = ml::parse_pools(&doc);
    addrs
        .iter()
        .map(|a| {
            pools
                .iter()
                .find(|p| &p.pool_address == a)
                .cloned()
                .ok_or_else(|| {
                    ApiError::bad(
                        "unknown_pool",
                        format!("Pool {a} was not found on GeckoTerminal."),
                    )
                })
        })
        .collect()
}

pub async fn create_live_session(
    st: &St,
    ws: &Ws,
    strategy_name: String,
    v: VersionRec,
    mut cfg: RunConfig,
    name: Option<String>,
    pools: Vec<String>,
) -> ApiResult<Json<Value>> {
    let hub = require_hub(st)?;
    let mut addrs: Vec<String> = pools.into_iter().map(|p| p.trim().to_string()).collect();
    addrs.dedup();
    if addrs.is_empty() || addrs.len() > MAX_POOLS_PER_SESSION {
        return Err(ApiError::bad(
            "invalid_pools",
            format!("Choose 1-{MAX_POOLS_PER_SESSION} pools from the live market list."),
        ));
    }
    if !addrs.iter().all(|a| is_solana_address(a)) {
        return Err(ApiError::bad(
            "invalid_pools",
            "Pool addresses must be Solana base58 addresses.",
        ));
    }
    let live_venues = ml::live_venue_ids();
    if !v
        .doc
        .universe
        .venues
        .iter()
        .any(|x| live_venues.contains(x))
    {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "no_live_venue",
            "This version only trades fixture venues. Create a live-data version first (it maps venues and widens the data-age limit for polling).",
        ));
    }
    let sessions = live_sessions(st);
    if sessions.len() >= MAX_LIVE_SESSIONS {
        return Err(ApiError::new(StatusCode::TOO_MANY_REQUESTS, "too_many_live_sessions", format!("At most {MAX_LIVE_SESSIONS} live paper sessions at once (free API rate limits). Stop one first.")));
    }
    let mut union = active_pools(&sessions);
    union.extend(addrs.iter().cloned());
    union.sort();
    union.dedup();
    if union.len() > MAX_LIVE_POOLS_TOTAL {
        return Err(ApiError::new(StatusCode::TOO_MANY_REQUESTS, "too_many_live_pools", format!("At most {MAX_LIVE_POOLS_TOTAL} distinct pools across live sessions, so each is polled about once a minute within the free API budget.")));
    }
    let pools = fetch_pools(&hub, &addrs).await?;
    if let Some(p) = pools.iter().find(|p| !p.supported) {
        return Err(ApiError::bad(
            "unsupported_pool",
            format!(
                "{}: {}",
                p.name,
                p.unsupported_reason.clone().unwrap_or_default()
            ),
        ));
    }
    let compiled = compile(&v.doc, &CompileContext::default())
        .map_err(|_| ApiError::bad("invalid_strategy", "Version no longer compiles"))?;
    let start = now_ms();
    let end = start + SESSION_HOURS * 3_600_000;
    let (ds, discovered) = ml::live_dataset(&pools, start, end);
    let warmup = compiled.resources.max_window_ms.clamp(120_000, 3_600_000);
    cfg.mode = Mode::LivePaper;
    cfg.max_traces = 4_000;
    cfg.warmup_ms = warmup;
    cfg.equity_sample_ms = 15_000;
    let ds = Arc::new(ds);
    let mut engine =
        Engine::new(ds.clone(), compiled, cfg).map_err(|e| ApiError::bad("engine_refused", e))?;
    let emergency = st.store.lock().unwrap().emergency(&ws.0);
    engine.risk.stop.emergency = emergency;
    let mut feeds = Vec::new();
    for (i, p) in pools.iter().enumerate() {
        let venue = ds.instruments[i].venue;
        feeds.push(PoolFeed::new(i as u32, venue, p).ok_or_else(|| {
            ApiError::bad("unsupported_pool", "Reserves could not be estimated.")
        })?);
    }
    let mut live = LiveFeedState {
        gap_open: vec![false; pools.len()],
        pools: pools.clone(),
        feeds,
        next_seq: 0,
        last_ok_ms: start,
        stale: false,
        lag_p50_ms: None,
        lag_max_ms: None,
        poll_errors: 0,
        last_error: None,
    };
    for mut ev in discovered {
        ev.seq = live.seq();
        engine.step(&ev);
    }
    let id = st.store.lock().unwrap().next_id("ps");
    let symbols: Vec<String> = pools.iter().map(|p| p.base_symbol.clone()).collect();
    let name = name
        .map(|n| n.trim().chars().take(80).collect::<String>())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| format!("{} · v{} · live", strategy_name, v.version));
    let mut sess = PaperSession {
        id: id.clone(),
        workspace: ws.0.clone(),
        name,
        strategy_id: String::new(),
        strategy_name,
        version: v.version,
        hash: v.hash.clone(),
        created_ms: start,
        status: "running".into(),
        speed: 1,
        engine,
        cursor: 0,
        virtual_now: start,
        log: vec![],
        live: Some(live),
    };
    sess.push_log(
        "started",
        &format!(
            "Live paper started on {}. Real trades from GeckoTerminal, simulated fills, virtual funds. Warm-up {} min: entries are blocked until rolling windows have filled. History before now is not replayed.",
            symbols.join(", "),
            warmup / 60_000
        ),
    );
    if emergency {
        sess.push_log(
            "emergency",
            "Workspace emergency stop is engaged: no new orders will be created.",
        );
    }
    Ok(Json(json!({"session": finish_create(st, ws, sess, id)})))
}

fn finish_create(st: &St, ws: &Ws, mut sess: PaperSession, id: String) -> Value {
    // strategy id is set by the caller through the version lookup
    let sid = st
        .store
        .lock()
        .unwrap()
        .strategies
        .values()
        .find(|r| r.workspace == ws.0 && r.versions.iter().any(|v| v.hash == sess.hash))
        .map(|r| r.id.clone())
        .unwrap_or_default();
    sess.strategy_id = sid.clone();
    st.store.lock().unwrap().audit(
        &ws.0,
        "paper.create_live",
        &id,
        format!("{sid} v{} live", sess.version),
    );
    let snap = sess.snapshot(false);
    st.paper
        .lock()
        .unwrap()
        .insert(id, Arc::new(Mutex::new(sess)));
    snap
}

// ------------------------------------------------------------------ routes

pub async fn providers(State(st): State<St>) -> Json<Value> {
    let market = match st.live() {
        Some(h) => {
            let s = h.status.lock().unwrap().clone();
            json!({"provider": "geckoterminal", "plan": h.gecko.plan(), "planLabel": h.gecko.plan().label(), "keySet": h.gecko.has_key(), "configured": true, "endpoint": h.gecko.endpoint_redacted(),
                   "attribution": ml::ATTRIBUTION, "rateLimitPerMin": h.gecko.limiter.max(), "usedLastMin": h.gecko.limiter.used(), "status": s,
                   "note": if h.gecko.has_key() { "Keyed CoinGecko plan (higher request budget). Real trades; reserves estimated; fills simulated." } else { "Free public API, no key. Real trades; reserves estimated; fills simulated." }})
        }
        None => {
            json!({"provider": "fixture", "configured": false, "note": "Synthetic fixture only. Set MARKET_DATA_PROVIDER=geckoterminal for live data."})
        }
    };
    let rpc = match st.rpc() {
        Some(r) => json!({"configured": true, "endpoint": r.url_redacted(), "access": "read-only"}),
        None => {
            json!({"configured": false, "note": "Set SOLANA_RPC_URL for read-only network status and wallet watch."})
        }
    };
    let signer = match st.signer() {
        Some(s) => {
            json!({"provider": "devnet-sandbox", "configured": true, "cluster": "devnet", "publicKey": s.signer.pubkey(), "endpoint": s.rpc.url_redacted(),
                          "policy": "Memo program only · sandbox key pays fees · no transfers · devnet genesis verified before every signature"})
        }
        None => {
            json!({"provider": "mock", "configured": false, "note": "Mock signer. Set SIGNER_PROVIDER=devnet-sandbox for a real devnet rehearsal."})
        }
    };
    Json(
        json!({"marketData": market, "solanaRpc": rpc, "signer": signer, "execution": {"provider": "mock", "liveTradingEnabled": false}}),
    )
}

#[derive(Deserialize)]
pub struct LiveMarketsQuery {
    #[serde(default)]
    q: Option<String>,
}

pub async fn live_markets(
    State(st): State<St>,
    Query(q): Query<LiveMarketsQuery>,
) -> ApiResult<Json<Value>> {
    let hub = require_hub(&st)?;
    let query = q.q.unwrap_or_default();
    let (fetched, pools) = if query.trim().is_empty() {
        let cached = hub.explorer.lock().unwrap().clone();
        match cached {
            Some((t, p)) if now_ms().saturating_sub(t) < EXPLORER_CACHE_MS => (t, p),
            _ => {
                let doc = hub.gecko.trending().await.map_err(|e| {
                    hub.err(&e);
                    adapter_err(e)
                })?;
                hub.ok();
                let p = ml::parse_pools(&doc);
                let t = now_ms();
                *hub.explorer.lock().unwrap() = Some((t, p.clone()));
                (t, p)
            }
        }
    } else {
        let doc = hub.gecko.search(&query).await.map_err(|e| {
            hub.err(&e);
            adapter_err(e)
        })?;
        hub.ok();
        (now_ms(), ml::parse_pools(&doc))
    };
    let rows = ml::market_rows(&pools, fetched, now_ms());
    Ok(Json(json!({
        "source": {"kind": "live", "provider": ml::SOURCE_ID, "attribution": ml::ATTRIBUTION, "fetchedMs": fetched, "query": query,
                   "note": "Real Solana pools. Liquidity in SOL is an estimate (half the USD liquidity). Token safety is not verified."},
        "markets": rows,
    })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveVariantBody {
    version: u32,
}

/// Create a new version that targets live venue families. A semantic change,
/// so it is a new immutable revision the user can inspect and diff.
pub async fn live_variant(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Path(id): Path<String>,
    Json(b): Json<LiveVariantBody>,
) -> ApiResult<Json<Value>> {
    let (doc, latest_version) = {
        let s = st.store.lock().unwrap();
        let rec = owned_strategy(&s, &ws.0, &id)?;
        let v = rec
            .versions
            .iter()
            .find(|v| v.version == b.version)
            .ok_or_else(|| ApiError::not_found("version"))?;
        (
            v.doc.clone(),
            rec.versions.last().map(|v| v.version).unwrap_or(1),
        )
    };
    let mut venues: Vec<String> = doc
        .universe
        .venues
        .iter()
        .map(|v| {
            ml::live_equivalent(v)
                .map(|x| x.to_string())
                .unwrap_or_else(|| v.clone())
        })
        .collect();
    if !venues.iter().any(|v| v.starts_with("live-")) {
        venues = vec![
            "live-pumpswap".into(),
            "live-pumpfun".into(),
            "live-raydium".into(),
            "live-meteora".into(),
        ];
    }
    venues.sort();
    venues.dedup();
    let mut value =
        serde_json::to_value(&doc).map_err(|e| ApiError::bad("invalid_strategy", e.to_string()))?;
    value["universe"]["venues"] = json!(venues);
    let old_age = doc.limits.max_data_age_ms;
    // Free public-API polling observes trades ~40-80 s after their block
    // time (measured). The gate stays honest: data age = now - block time.
    let new_age = old_age.max(120_000);
    value["limits"]["maxDataAgeMs"] = json!(new_age);
    let (doc2, hash) = validated(&value)?;
    let mut s = st.store.lock().unwrap();
    let rec = owned_strategy(&s, &ws.0, &id)?;
    if let Some(existing) = rec.versions.iter().find(|v| v.hash == hash) {
        return Ok(Json(json!({"version": existing, "existing": true})));
    }
    let note = format!(
        "Live-data variant of v{}: venues mapped to live families ({}); max data age {} s → {} s because public-API polling adds seconds of delay.",
        b.version,
        venues.join(", "),
        old_age / 1000,
        new_age / 1000
    );
    let v = VersionRec {
        version: latest_version + 1,
        hash,
        doc: doc2,
        created_ms: now_ms(),
        parent: Some(b.version),
        note,
        source: "live_variant".into(),
        provenance: None,
    };
    s.commit(Record::Version {
        strategy_id: id.clone(),
        rec: v.clone(),
    })
    .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "storage", e.to_string()))?;
    s.audit(
        &ws.0,
        "strategy.live_variant",
        &id,
        format!("v{} {}", v.version, v.hash),
    );
    Ok(Json(json!({"version": v, "existing": false})))
}

pub async fn wallet(State(st): State<St>, Path(address): Path<String>) -> ApiResult<Json<Value>> {
    let rpc = st.rpc().ok_or_else(|| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "rpc_unavailable",
            "Solana RPC is not configured. Set SOLANA_RPC_URL (read-only).",
        )
    })?;
    if !is_solana_address(&address) {
        return Err(ApiError::bad("invalid_address", "Not a Solana address."));
    }
    let cluster = rpc.cluster().await.map_err(adapter_err)?;
    let (lamports, slot) = rpc.balance(&address).await.map_err(adapter_err)?;
    let tokens = rpc.token_holdings(&address).await.map_err(adapter_err)?;
    Ok(Json(json!({
        "address": address, "cluster": cluster, "slot": slot, "commitment": "confirmed",
        "lamports": lamports.to_string(), "tokens": tokens, "observedMs": now_ms(),
        "access": "read-only: public balances only. This connection cannot sign or move funds.",
    })))
}

pub async fn network(State(st): State<St>) -> ApiResult<Json<Value>> {
    let rpc = st.rpc().ok_or_else(|| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "rpc_unavailable",
            "Solana RPC is not configured.",
        )
    })?;
    let t0 = std::time::Instant::now();
    let cluster = rpc.cluster().await.map_err(adapter_err)?;
    let rtt = t0.elapsed().as_millis() as u64;
    let slot = rpc.slot().await.map_err(adapter_err)?;
    let health = rpc.health().await.map_err(adapter_err)?;
    let version = rpc.version().await.unwrap_or_else(|_| "unknown".into());
    Ok(Json(
        json!({"cluster": cluster, "slot": slot, "healthy": health.is_none(), "healthDetail": health, "version": version, "rttMs": rtt, "endpoint": rpc.url_redacted(), "observedMs": now_ms()}),
    ))
}

fn require_signer(st: &St) -> ApiResult<Arc<SignerState>> {
    st.signer().ok_or_else(|| {
        ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "signer_unavailable", "The devnet sandbox signer is not configured. Start the API with SIGNER_PROVIDER=devnet-sandbox (pnpm dev:live).")
    })
}

pub async fn signer_status(State(st): State<St>) -> ApiResult<Json<Value>> {
    let s = require_signer(&st)?;
    let cluster = s.rpc.cluster().await.ok();
    let bal = s.rpc.balance(&s.signer.pubkey()).await.ok();
    Ok(Json(json!({
        "publicKey": s.signer.pubkey(), "cluster": cluster, "clusterOk": cluster == Some(Cluster::Devnet),
        "lamports": bal.map(|b| b.0.to_string()), "feeLamports": studio_adapters::signer::FEE_PER_SIGNATURE,
        "explorerUrl": format!("https://explorer.solana.com/address/{}?cluster=devnet", s.signer.pubkey()),
        "faucetUrl": "https://faucet.solana.com",
        "policy": ["Signs for Solana devnet only (genesis hash verified before each signature)", "SPL Memo program only — no transfers, no token instructions", "The sandbox key pays the fee; no other writable account", "Blocked by the workspace emergency stop; never signs in live mode", "Key generated locally; never shown, exported or sent to a model"],
    })))
}

pub async fn signer_airdrop(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
) -> ApiResult<Json<Value>> {
    let s = require_signer(&st)?;
    let sig = s
        .signer
        .airdrop(&s.rpc, 500_000_000)
        .await
        .map_err(|e| ApiError::new(StatusCode::BAD_GATEWAY, "airdrop_failed", e))?;
    st.store.lock().unwrap().audit(
        &ws.0,
        "signer.airdrop",
        &s.signer.pubkey(),
        "0.5 devnet SOL requested",
    );
    Ok(Json(
        json!({"signature": sig, "message": "Devnet airdrop requested (0.5 devnet SOL, no real value). It may take a few seconds to appear."}),
    ))
}

pub async fn devnet_rehearsal(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let s = require_signer(&st)?;
    let dep = st
        .store
        .lock()
        .unwrap()
        .deployments
        .get(&id)
        .filter(|d| d.workspace == ws.0)
        .cloned()
        .ok_or_else(|| ApiError::not_found("deployment"))?;
    if s.busy.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "signer_busy",
            "A devnet rehearsal is already in progress.",
        ));
    }
    let memo = format!(
        "ai-trading-studio rehearsal {} {}",
        dep.id,
        dep.hash
            .trim_start_matches("sha256:")
            .chars()
            .take(12)
            .collect::<String>()
    );
    let st2 = st.clone();
    let ws2 = ws.0.clone();
    let dep_id = dep.id.clone();
    let gate = move || {
        let store = st2.store.lock().unwrap();
        Gate {
            live_mode: false,
            emergency: store.emergency(&ws2),
            deployment_rehearsed: store
                .deployments
                .get(&dep_id)
                .is_some_and(|d| d.status == "rehearsed"),
        }
    };
    let record = s.signer.rehearse(&s.rpc, &memo, gate).await;
    s.busy.store(false, std::sync::atomic::Ordering::SeqCst);
    let rid = st.store.lock().unwrap().next_id("dr");
    let v = json!({"id": rid, "deploymentId": dep.id, "createdMs": now_ms(), "record": record});
    st.store.lock().unwrap().audit(
        &ws.0,
        "deployment.devnet_rehearsal",
        &dep.id,
        format!(
            "{} {}",
            record.state,
            record.signature.clone().unwrap_or_default()
        ),
    );
    st.rehearsals
        .lock()
        .unwrap()
        .insert(rid, (ws.0.clone(), v.clone()));
    Ok(Json(v))
}

pub async fn list_rehearsals(State(st): State<St>, Extension(ws): Extension<Ws>) -> Json<Value> {
    let mut list: Vec<Value> = st
        .rehearsals
        .lock()
        .unwrap()
        .values()
        .filter(|(w, _)| *w == ws.0)
        .map(|(_, v)| v.clone())
        .collect();
    list.sort_by(|a, b| b["createdMs"].as_u64().cmp(&a["createdMs"].as_u64()));
    Json(json!({"rehearsals": list}))
}

/// Re-poll a rehearsal's signature (e.g. to observe finalization).
pub async fn refresh_rehearsal(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let s = require_signer(&st)?;
    let mut v = st
        .rehearsals
        .lock()
        .unwrap()
        .get(&id)
        .filter(|(w, _)| *w == ws.0)
        .map(|(_, v)| v.clone())
        .ok_or_else(|| ApiError::not_found("rehearsal"))?;
    let mut rec: RehearsalRecord = serde_json::from_value(v["record"].clone())
        .map_err(|_| ApiError::not_found("rehearsal"))?;
    rec.refresh(&s.rpc).await;
    v["record"] = json!(rec);
    st.rehearsals
        .lock()
        .unwrap()
        .insert(id, (ws.0.clone(), v.clone()));
    Ok(Json(v))
}
