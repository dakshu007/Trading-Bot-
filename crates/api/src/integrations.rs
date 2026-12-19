//! Runtime-switchable integrations: live market data, read-only Solana RPC and the devnet
//! sandbox signer. The owner turns them on, pastes an optional API key or RPC URL, and applies
//! them from Settings without restarting.
//!
//! Safety properties:
//! - Every enabled, changed integration is checked against the real service before it is
//!   applied; if any check fails nothing changes.
//! - Secrets (market-data API key, RPC URL, which may embed a key) are never returned to the
//!   browser, logged, written to the audit trail or passed to a model. Responses say only
//!   whether a secret is set, plus the redacted host.
//! - Saved settings live in `DATA_DIR/integrations.json` (owner-only file mode on Unix;
//!   `.data/` is git-ignored). With `DATA_DIR=:memory:` they last until the process exits.
//! - Only browser requests from localhost may change them (Origin check) and the API binds to
//!   127.0.0.1 by default.
//! - Nothing here can enable real-money execution: there is no mainnet signer and no live
//!   execution adapter to switch on, and private keys are never accepted.

use crate::live::{LiveHub, SignerState};
use crate::*;
use axum::Extension;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use studio_adapters::gecko::{ApiKey, GeckoClient, Plan};
use studio_adapters::signer::DevnetSigner;
use studio_adapters::solana::{Cluster, SolanaRpc, DEFAULT_MAINNET_RPC};

const FILE: &str = "integrations.json";

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedMarket {
    pub enabled: bool,
    pub plan: Plan,
    /// Secret. Never serialized into an API response.
    pub api_key: Option<String>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedRpc {
    pub enabled: bool,
    /// Secret (provider URLs often carry a key). `None` = public mainnet endpoint.
    pub url: Option<String>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSigner {
    pub enabled: bool,
}

/// Persisted settings. Deliberately not `Debug`: it holds secrets.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    pub version: u32,
    pub market_data: SavedMarket,
    pub solana_rpc: SavedRpc,
    pub devnet_signer: SavedSigner,
    pub updated_ms: u64,
}

impl Saved {
    /// What the startup flags (`pnpm dev` / `pnpm dev:live` / env) ask for.
    pub fn from_env(cfg: &AppConfig) -> Self {
        Saved {
            version: 1,
            market_data: SavedMarket {
                enabled: cfg.market_provider == "geckoterminal",
                plan: Plan::Public,
                api_key: None,
            },
            solana_rpc: SavedRpc {
                enabled: cfg.solana_rpc_url.is_some(),
                url: cfg
                    .solana_rpc_url
                    .clone()
                    .filter(|u| u != DEFAULT_MAINNET_RPC),
            },
            devnet_signer: SavedSigner {
                enabled: cfg.signer_provider == "devnet-sandbox",
            },
            updated_ms: 0,
        }
    }
}

/// The integrations currently in effect.
pub struct Active {
    pub live: Option<Arc<LiveHub>>,
    pub rpc: Option<Arc<SolanaRpc>>,
    pub signer: Option<Arc<SignerState>>,
    pub saved: Saved,
    /// `settings` (saved from the Settings page) or `startup` (env / `pnpm dev:live`).
    pub origin: &'static str,
}

type Built = (
    Option<Arc<LiveHub>>,
    Option<Arc<SolanaRpc>>,
    Option<Arc<SignerState>>,
);

/// Construct clients from settings. No network I/O.
pub fn build(saved: &Saved, cfg: &AppConfig) -> Result<Built, String> {
    let live = if saved.market_data.enabled {
        let m = &saved.market_data;
        let key = match &m.api_key {
            Some(k) => Some(ApiKey::parse(k).map_err(|e| e.to_string())?),
            None => None,
        };
        let gecko = match (m.plan, &cfg.market_endpoint) {
            (Plan::Public, Some(ep)) => {
                GeckoClient::new(Some(ep), studio_adapters::gecko::DEFAULT_RATE_PER_MIN)
            }
            _ => GeckoClient::for_plan(m.plan, key),
        }
        .map_err(|e| e.to_string())?;
        Some(Arc::new(LiveHub::new(gecko)))
    } else {
        None
    };
    let rpc = if saved.solana_rpc.enabled {
        let url = saved
            .solana_rpc
            .url
            .as_deref()
            .unwrap_or(DEFAULT_MAINNET_RPC);
        Some(Arc::new(SolanaRpc::new(url).map_err(|e| e.to_string())?))
    } else {
        None
    };
    let signer = if saved.devnet_signer.enabled {
        let signer = match &cfg.data_dir {
            Some(dir) => DevnetSigner::load_or_create(&dir.join("devnet-sandbox-key.json"))
                .map_err(|e| e.to_string())?,
            // In-memory mode: a throwaway key for this process only.
            None => DevnetSigner::random_ephemeral()?,
        };
        Some(Arc::new(SignerState {
            signer,
            rpc: SolanaRpc::new(&cfg.devnet_rpc_url).map_err(|e| e.to_string())?,
            busy: Default::default(),
        }))
    } else {
        None
    };
    Ok((live, rpc, signer))
}

fn file_path(cfg: &AppConfig) -> Option<PathBuf> {
    cfg.data_dir.as_ref().map(|d| d.join(FILE))
}

fn load_file(path: &Path) -> Option<Saved> {
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn write_file(path: &Path, saved: &Saved) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(saved).map_err(std::io::Error::other)?;
    {
        use std::io::Write;
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
    }
    std::fs::rename(&tmp, path)
}

/// Startup: saved settings win over startup flags; a broken file falls back to the flags.
pub fn initial(cfg: &AppConfig) -> anyhow::Result<Active> {
    if let Some(saved) = file_path(cfg).as_deref().and_then(load_file) {
        match build(&saved, cfg) {
            Ok((live, rpc, signer)) => {
                return Ok(Active {
                    live,
                    rpc,
                    signer,
                    saved,
                    origin: "settings",
                })
            }
            Err(e) => {
                tracing::warn!(error = %e, "saved integration settings are invalid; using startup flags")
            }
        }
    }
    let saved = Saved::from_env(cfg);
    let (live, rpc, signer) = build(&saved, cfg).map_err(anyhow::Error::msg)?;
    Ok(Active {
        live,
        rpc,
        signer,
        saved,
        origin: "startup",
    })
}

/// Status without secrets.
fn status(st: &App) -> Value {
    let a = st.integ.read().unwrap();
    let m = &a.saved.market_data;
    let market = json!({
        "enabled": a.live.is_some(),
        "plan": m.plan,
        "planLabel": m.plan.label(),
        "keySet": m.api_key.is_some(),
        "endpoint": a.live.as_ref().map(|h| h.gecko.endpoint_redacted()),
        "rateLimitPerMin": a.live.as_ref().map(|h| h.gecko.limiter.max()),
        "pollEveryMs": a.live.as_ref().map(|h| h.poll_every_ms()),
    });
    let rpc = json!({
        "enabled": a.rpc.is_some(),
        "custom": a.saved.solana_rpc.url.is_some(),
        "endpoint": a.rpc.as_ref().map(|r| r.url_redacted()),
    });
    let signer = json!({
        "enabled": a.signer.is_some(),
        "publicKey": a.signer.as_ref().map(|s| s.signer.pubkey()),
        "cluster": "devnet",
    });
    let plans: Vec<Value> = [Plan::Public, Plan::CoingeckoDemo, Plan::CoingeckoPro]
        .iter()
        .map(|p| json!({"id": p, "label": p.label(), "needsKey": p.key_header().is_some(), "rateLimitPerMin": p.rate_per_min()}))
        .collect();
    json!({
        "origin": a.origin,
        "persisted": st.cfg.data_dir.is_some(),
        "file": st.cfg.data_dir.as_ref().map(|_| format!("DATA_DIR/{FILE}")),
        "updatedMs": if a.saved.updated_ms > 0 { Some(a.saved.updated_ms) } else { None },
        "marketData": market,
        "solanaRpc": rpc,
        "devnetSigner": signer,
        "plans": plans,
        "modelProvider": {"available": false, "note": "The real Claude adapter is not built yet; the assistant uses the local mock. A key field will appear here when it is."},
        "realMoney": {"available": false, "note": "No live execution adapter or mainnet signer exists in this build. Private keys and seed phrases are never accepted."},
    })
}

pub async fn get_integrations(State(st): State<St>) -> Json<Value> {
    Json(status(&st))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MarketBody {
    enabled: bool,
    #[serde(default)]
    plan: Option<Plan>,
    /// Absent: keep the saved key. Empty string: remove it.
    #[serde(default)]
    api_key: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RpcBody {
    enabled: bool,
    /// Absent: keep. Empty string: back to the public mainnet endpoint.
    #[serde(default)]
    url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SignerBody {
    enabled: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateBody {
    #[serde(default)]
    market_data: Option<MarketBody>,
    #[serde(default)]
    solana_rpc: Option<RpcBody>,
    #[serde(default)]
    devnet_signer: Option<SignerBody>,
}

/// Only a browser on this machine may change integrations. Non-browser clients send no Origin.
fn check_origin(headers: &HeaderMap) -> ApiResult<()> {
    let Some(origin) = headers.get("origin").and_then(|v| v.to_str().ok()) else {
        return Ok(());
    };
    let host = origin
        .split_once("://")
        .map(|(_, r)| r)
        .unwrap_or(origin)
        .split('/')
        .next()
        .unwrap_or("");
    let host = if host.starts_with('[') {
        host.split(']')
            .next()
            .map(|h| format!("{h}]"))
            .unwrap_or_default()
    } else {
        host.split(':').next().unwrap_or("").to_string()
    };
    if ["localhost", "127.0.0.1", "[::1]"].contains(&host.as_str()) {
        Ok(())
    } else {
        Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "origin_not_allowed",
            "Integrations can only be changed from the app running on this machine.",
        ))
    }
}

#[derive(Serialize)]
struct Check {
    item: &'static str,
    ok: bool,
    message: String,
}

/// One real request per enabled integration whose settings changed.
async fn verify(next: &Built, changed: [bool; 3]) -> Vec<Check> {
    let mut out = Vec::new();
    if let (Some(h), true) = (&next.0, changed[0]) {
        out.push(match h.gecko.trending().await {
            Ok(doc) => {
                let n = studio_market_data::live::parse_pools(&doc).len();
                Check {
                    item: "marketData",
                    ok: n > 0,
                    message: if n > 0 {
                        format!("{} answered: {n} Solana pools", h.gecko.plan().label())
                    } else {
                        "Connected, but the response held no Solana pools; check the plan and key."
                            .into()
                    },
                }
            }
            Err(e) => Check {
                item: "marketData",
                ok: false,
                message: e.to_string(),
            },
        });
    }
    if let (Some(r), true) = (&next.1, changed[1]) {
        out.push(match r.cluster().await {
            Ok(c) => Check {
                item: "solanaRpc",
                ok: true,
                message: format!("Connected to Solana {}", cluster_name(c)),
            },
            Err(e) => Check {
                item: "solanaRpc",
                ok: false,
                message: e.to_string(),
            },
        });
    }
    if let (Some(s), true) = (&next.2, changed[2]) {
        out.push(match s.rpc.cluster().await {
            Ok(Cluster::Devnet) => Check {
                item: "devnetSigner",
                ok: true,
                message: "Devnet verified by genesis hash".into(),
            },
            Ok(c) => Check {
                item: "devnetSigner",
                ok: false,
                message: format!(
                    "Refused: the signer endpoint is {}, not devnet",
                    cluster_name(c)
                ),
            },
            Err(e) => Check {
                item: "devnetSigner",
                ok: false,
                message: e.to_string(),
            },
        });
    }
    out
}

fn cluster_name(c: Cluster) -> &'static str {
    match c {
        Cluster::Mainnet => "mainnet",
        Cluster::Devnet => "devnet",
        Cluster::Testnet => "testnet",
        Cluster::Unknown => "an unknown cluster",
    }
}

fn summary(s: &Saved) -> String {
    // Audit text: never includes the key or URL.
    format!(
        "market={} ({:?}, key {}), rpc={} ({}), devnet signer={}",
        if s.market_data.enabled { "on" } else { "off" },
        s.market_data.plan,
        if s.market_data.api_key.is_some() {
            "set"
        } else {
            "not set"
        },
        if s.solana_rpc.enabled { "on" } else { "off" },
        if s.solana_rpc.url.is_some() {
            "custom endpoint"
        } else {
            "public endpoint"
        },
        if s.devnet_signer.enabled { "on" } else { "off" },
    )
}

pub async fn update_integrations(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    headers: HeaderMap,
    Json(b): Json<UpdateBody>,
) -> ApiResult<Json<Value>> {
    check_origin(&headers)?;
    let current = st.integ.read().unwrap().saved.clone();
    let mut next = current.clone();
    if let Some(m) = b.market_data {
        next.market_data.enabled = m.enabled;
        if let Some(p) = m.plan {
            next.market_data.plan = p;
        }
        match m.api_key.as_deref().map(str::trim) {
            Some("") => next.market_data.api_key = None,
            Some(k) => {
                ApiKey::parse(k).map_err(|e| ApiError::bad("invalid_api_key", e.to_string()))?;
                next.market_data.api_key = Some(k.to_string());
            }
            None => {}
        }
        if next.market_data.plan == Plan::Public {
            next.market_data.api_key = None;
        } else if next.market_data.enabled && next.market_data.api_key.is_none() {
            return Err(ApiError::bad(
                "api_key_required",
                format!("{} needs an API key.", next.market_data.plan.label()),
            ));
        }
    }
    if let Some(r) = b.solana_rpc {
        next.solana_rpc.enabled = r.enabled;
        match r.url.as_deref().map(str::trim) {
            Some("") => next.solana_rpc.url = None,
            Some(u) => {
                if u.len() > 300 || u.chars().any(|c| c.is_whitespace() || c.is_control()) {
                    return Err(ApiError::bad(
                        "invalid_rpc_url",
                        "RPC URL must be a single https:// URL under 300 characters.",
                    ));
                }
                SolanaRpc::new(u).map_err(|e| ApiError::bad("invalid_rpc_url", e.to_string()))?;
                next.solana_rpc.url = Some(u.to_string());
            }
            None => {}
        }
    }
    if let Some(s) = b.devnet_signer {
        next.devnet_signer.enabled = s.enabled;
    }
    next.version = 1;
    next.updated_ms = now_ms();

    let built = build(&next, &st.cfg).map_err(|e| ApiError::bad("invalid_settings", e))?;
    let changed = [
        next.market_data != current.market_data,
        next.solana_rpc != current.solana_rpc,
        next.devnet_signer != current.devnet_signer,
    ];
    let checks = verify(&built, changed).await;
    if checks.iter().any(|c| !c.ok) {
        // Nothing applied. 200 with `applied: false` so the page can show each check's result.
        let mut body = status(&st);
        body["applied"] = json!(false);
        body["checks"] = json!(checks);
        return Ok(Json(body));
    }
    if let Some(path) = file_path(&st.cfg) {
        write_file(&path, &next).map_err(|e| {
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "storage",
                format!("could not save settings: {e}"),
            )
        })?;
    }
    {
        let mut a = st.integ.write().unwrap();
        a.live = built.0;
        a.rpc = built.1;
        a.signer = built.2;
        a.saved = next.clone();
        a.origin = "settings";
    }
    st.store
        .lock()
        .unwrap()
        .audit(&ws.0, "integrations.update", "integrations", summary(&next));
    tracing::info!(summary = %summary(&next), "integrations updated from Settings");
    let mut body = status(&st);
    body["applied"] = json!(true);
    body["checks"] = json!(checks);
    Ok(Json(body))
}

/// Forget saved settings and go back to the startup flags.
pub async fn reset_integrations(
    State(st): State<St>,
    Extension(ws): Extension<Ws>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    check_origin(&headers)?;
    if let Some(path) = file_path(&st.cfg) {
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(ApiError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "storage",
                    e.to_string(),
                ))
            }
        }
    }
    let saved = Saved::from_env(&st.cfg);
    let built = build(&saved, &st.cfg).map_err(|e| ApiError::bad("invalid_settings", e))?;
    {
        let mut a = st.integ.write().unwrap();
        a.live = built.0;
        a.rpc = built.1;
        a.signer = built.2;
        a.saved = saved;
        a.origin = "startup";
    }
    st.store.lock().unwrap().audit(
        &ws.0,
        "integrations.reset",
        "integrations",
        "back to startup flags; saved settings and keys deleted",
    );
    Ok(Json(status(&st)))
}
