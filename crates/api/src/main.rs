//! Control API (Axum). Workspace-scoped, bearer-authenticated (local dev
//! tokens), never on the trading hot path. Live trading is not wired: the
//! activation endpoint always refuses with `live_trading_disabled`.
//! Optional, opt-in integrations (live market data, read-only Solana RPC,
//! devnet sandbox signer) live in `live.rs` and are off by default.

mod live;
mod paper;
mod routes;
mod store;

use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::json;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use studio_ai::evals::EvalReport;
use studio_ai::ModelConfig;
use studio_market_data::{generate, market_snapshot, Dataset, FixtureConfig, MarketRow};

pub use store::*;

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub addr: String,
    pub data_dir: Option<PathBuf>,
    pub tokens: HashMap<String, String>,
    pub model: ModelConfig,
    pub live_requested: bool,
    /// `fixture` (default) or `geckoterminal`.
    pub market_provider: String,
    pub market_endpoint: Option<String>,
    /// Read-only Solana RPC for network status and wallet watch.
    pub solana_rpc_url: Option<String>,
    /// `mock` (default) or `devnet-sandbox`.
    pub signer_provider: String,
    pub devnet_rpc_url: String,
}

impl AppConfig {
    pub fn from_env() -> anyhow::Result<Self> {
        let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_string());
        let mode = env("APP_MODE", "demo");
        let live_requested = env("ENABLE_LIVE_TRADING", "false") == "true";
        if mode != "demo" {
            anyhow::bail!("APP_MODE={mode} is not supported in this build; only `demo` exists. Live configuration is incomplete by design.");
        }
        if env("EXECUTION_PROVIDER", "mock") != "mock" {
            anyhow::bail!("Only the mock execution provider exists in this build. Real-money execution is not implemented.");
        }
        let signer_provider = env("SIGNER_PROVIDER", "mock");
        if !["mock", "devnet-sandbox"].contains(&signer_provider.as_str()) {
            anyhow::bail!("SIGNER_PROVIDER must be `mock` or `devnet-sandbox`; no mainnet signer exists in this build.");
        }
        let market_provider = env("MARKET_DATA_PROVIDER", "fixture");
        if !["fixture", "geckoterminal"].contains(&market_provider.as_str()) {
            anyhow::bail!("MARKET_DATA_PROVIDER must be `fixture` or `geckoterminal`.");
        }
        let opt = |k: &str| {
            std::env::var(k)
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        let mut tokens = HashMap::new();
        for pair in env(
            "DEV_API_TOKENS",
            &format!("{}:ws_demo", env("DEV_API_TOKEN", "dev-local-token")),
        )
        .split(',')
        {
            if let Some((t, w)) = pair.split_once(':') {
                tokens.insert(t.trim().to_string(), w.trim().to_string());
            }
        }
        let data_dir = env("DATA_DIR", ".data");
        Ok(AppConfig {
            addr: env("API_ADDR", "127.0.0.1:8787"),
            data_dir: if data_dir == ":memory:" {
                None
            } else {
                Some(PathBuf::from(data_dir))
            },
            tokens,
            model: ModelConfig {
                provider: env("MODEL_PROVIDER", "mock"),
                opus: env("MODEL_OPUS", "claude-opus-5-5"),
                sonnet: env("MODEL_SONNET", "claude-sonnet-5-5"),
                haiku: env("MODEL_HAIKU", "claude-haiku-5-5"),
            },
            live_requested,
            market_provider,
            market_endpoint: opt("MARKET_DATA_ENDPOINT"),
            solana_rpc_url: opt("SOLANA_RPC_URL"),
            signer_provider,
            devnet_rpc_url: opt("SOLANA_DEVNET_RPC_URL")
                .unwrap_or_else(|| studio_adapters::solana::DEFAULT_DEVNET_RPC.into()),
        })
    }
}

pub struct App {
    pub cfg: AppConfig,
    pub ds: Arc<Dataset>,
    pub markets: Vec<MarketRow>,
    pub store: Mutex<Store>,
    pub jobs: Mutex<HashMap<String, routes::Job>>,
    pub paper: Mutex<HashMap<String, Arc<Mutex<paper::PaperSession>>>>,
    pub evals: EvalReport,
    pub started: Instant,
    pub requests: AtomicU64,
    pub assistant_requests: AtomicU64,
    pub live: Option<Arc<live::LiveHub>>,
    pub rpc: Option<Arc<studio_adapters::solana::SolanaRpc>>,
    pub signer: Option<Arc<live::SignerState>>,
    /// Devnet rehearsal records: id → (workspace, record).
    pub rehearsals: Mutex<HashMap<String, (String, serde_json::Value)>>,
}

pub type St = Arc<App>;

#[derive(Clone, Debug)]
pub struct Ws(pub String);

static REQ_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub code: String,
    pub message: String,
}

impl ApiError {
    pub fn new(status: StatusCode, code: &str, message: impl Into<String>) -> Self {
        ApiError {
            status,
            code: code.into(),
            message: message.into(),
        }
    }
    pub fn not_found(what: &str) -> Self {
        Self::new(
            StatusCode::NOT_FOUND,
            "not_found",
            format!("{what} not found"),
        )
    }
    pub fn bad(code: &str, msg: impl Into<String>) -> Self {
        Self::new(StatusCode::UNPROCESSABLE_ENTITY, code, msg)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let rid = format!("req_{:08}", REQ_ID.fetch_add(1, Ordering::Relaxed));
        (
            self.status,
            Json(json!({"error": {"code": self.code, "message": self.message, "requestId": rid}})),
        )
            .into_response()
    }
}

pub type ApiResult<T> = Result<T, ApiError>;

async fn auth(State(st): State<St>, headers: HeaderMap, mut req: Request, next: Next) -> Response {
    st.requests.fetch_add(1, Ordering::Relaxed);
    let token = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(|s| s.trim().to_string());
    match token.and_then(|t| st.cfg.tokens.get(&t).cloned()) {
        Some(ws) => {
            req.extensions_mut().insert(Ws(ws));
            next.run(req).await
        }
        None => ApiError::new(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Missing or invalid bearer token",
        )
        .into_response(),
    }
}

pub fn build_app(cfg: AppConfig) -> anyhow::Result<St> {
    let ds = Arc::new(generate(&FixtureConfig::default()));
    let markets = market_snapshot(&ds, ds.manifest.interval_end_ms - 1);
    let store = Store::open(cfg.data_dir.clone())?;
    let corpus =
        studio_ai::evals::load_corpus(studio_ai::evals::CORPUS_V1).map_err(anyhow::Error::msg)?;
    let evals =
        studio_ai::evals::run_eval(&studio_ai::mock::MockModelProvider, &cfg.model, &corpus);
    let live = if cfg.market_provider == "geckoterminal" {
        let gecko = studio_adapters::gecko::GeckoClient::new(
            cfg.market_endpoint.as_deref(),
            studio_adapters::gecko::DEFAULT_RATE_PER_MIN,
        )
        .map_err(anyhow::Error::msg)?;
        Some(Arc::new(live::LiveHub {
            gecko,
            explorer: Mutex::new(None),
            status: Mutex::new(Default::default()),
            backoff_until_ms: Default::default(),
        }))
    } else {
        None
    };
    let rpc = match &cfg.solana_rpc_url {
        Some(u) => Some(Arc::new(
            studio_adapters::solana::SolanaRpc::new(u).map_err(anyhow::Error::msg)?,
        )),
        None => None,
    };
    let signer = if cfg.signer_provider == "devnet-sandbox" {
        let dir = cfg.data_dir.clone().ok_or_else(|| {
            anyhow::anyhow!(
                "SIGNER_PROVIDER=devnet-sandbox needs a DATA_DIR to keep its throwaway key"
            )
        })?;
        let signer = studio_adapters::signer::DevnetSigner::load_or_create(
            &dir.join("devnet-sandbox-key.json"),
        )
        .map_err(anyhow::Error::msg)?;
        Some(Arc::new(live::SignerState {
            signer,
            rpc: studio_adapters::solana::SolanaRpc::new(&cfg.devnet_rpc_url)
                .map_err(anyhow::Error::msg)?,
            busy: Default::default(),
        }))
    } else {
        None
    };
    let app = Arc::new(App {
        cfg,
        ds,
        markets,
        store: Mutex::new(store),
        jobs: Mutex::new(HashMap::new()),
        paper: Mutex::new(HashMap::new()),
        evals,
        started: Instant::now(),
        requests: AtomicU64::new(0),
        assistant_requests: AtomicU64::new(0),
        live,
        rpc,
        signer,
        rehearsals: Mutex::new(HashMap::new()),
    });
    routes::restore_jobs(&app);
    Ok(app)
}

pub fn router(st: St) -> Router {
    let authed = Router::new()
        .route("/v1/meta", get(routes::meta))
        .route("/v1/features", get(routes::features))
        .route("/v1/templates", get(routes::templates))
        .route("/v1/markets", get(routes::markets))
        .route("/v1/markets/{id}", get(routes::market_detail))
        .route("/v1/assistant/messages", post(routes::assistant))
        .route("/v1/strategies/validate", post(routes::validate))
        .route(
            "/v1/strategies",
            get(routes::list_strategies).post(routes::create_strategy),
        )
        .route("/v1/strategies/{id}", get(routes::get_strategy))
        .route(
            "/v1/strategies/{id}/versions",
            get(routes::list_versions).post(routes::create_version),
        )
        .route("/v1/strategies/{id}/diff", get(routes::diff_versions))
        .route(
            "/v1/backtests",
            get(routes::list_backtests).post(routes::create_backtest),
        )
        .route("/v1/backtests/{id}", get(routes::get_backtest))
        .route("/v1/backtests/{id}/cancel", post(routes::cancel_backtest))
        .route("/v1/backtests/{id}/export", get(routes::export_backtest))
        .route("/v1/decisions/{id}", get(routes::get_decision))
        .route("/v1/paper/sessions", get(paper::list).post(paper::create))
        .route("/v1/paper/sessions/{id}", get(paper::get))
        .route("/v1/paper/sessions/{id}/actions", post(paper::action))
        .route(
            "/v1/experiments",
            get(routes::list_experiments).post(routes::create_experiment),
        )
        .route("/v1/experiments/{id}", get(routes::get_experiment))
        .route("/v1/deployments", get(routes::list_deployments))
        .route("/v1/deployments/rehearse", post(routes::rehearse))
        .route("/v1/deployments/{id}/activate", post(routes::activate))
        .route("/v1/deployments/{id}/stop", post(routes::stop_deployment))
        .route(
            "/v1/workspace/emergency-stop",
            get(routes::stop_state).post(routes::emergency_stop),
        )
        .route("/v1/orders", get(routes::orders))
        .route("/v1/portfolio", get(routes::portfolio))
        .route("/v1/model-evals", get(routes::model_evals))
        .route("/v1/operations", get(routes::operations))
        .route("/v1/audit", get(routes::audit))
        .route("/v1/providers", get(live::providers))
        .route("/v1/live/markets", get(live::live_markets))
        .route("/v1/strategies/{id}/live-variant", post(live::live_variant))
        .route("/v1/solana/network", get(live::network))
        .route("/v1/wallet/{address}", get(live::wallet))
        .route("/v1/signer", get(live::signer_status))
        .route("/v1/signer/airdrop", post(live::signer_airdrop))
        .route(
            "/v1/deployments/{id}/devnet-rehearsal",
            post(live::devnet_rehearsal),
        )
        .route("/v1/devnet-rehearsals", get(live::list_rehearsals))
        .route(
            "/v1/devnet-rehearsals/{id}/refresh",
            post(live::refresh_rehearsal),
        )
        .route_layer(middleware::from_fn_with_state(st.clone(), auth));
    Router::new()
        .route("/v1/health", get(routes::health))
        .merge(authed)
        .layer(DefaultBodyLimit::max(256 * 1024))
        .with_state(st)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let cfg = AppConfig::from_env()?;
    if cfg.live_requested {
        tracing::warn!("ENABLE_LIVE_TRADING=true was set, but this build has no live adapter. A single flag never enables trading; continuing in demo mode with live paths refused.");
    }
    let addr = cfg.addr.clone();
    let app = build_app(cfg)?;
    tracing::info!(events = app.ds.events.len(), dataset = %app.ds.manifest.hash, "synthetic fixture loaded");
    paper::spawn_pacer(app.clone());
    live::spawn_poller(app.clone());
    if let Some(h) = &app.live {
        tracing::info!(endpoint = %h.gecko.endpoint_redacted(), "live market data enabled (GeckoTerminal, simulated fills)");
    }
    if let Some(r) = &app.rpc {
        tracing::info!(endpoint = %r.url_redacted(), "read-only Solana RPC enabled");
    }
    if let Some(s) = &app.signer {
        tracing::info!(pubkey = %s.signer.pubkey(), "devnet sandbox signer enabled (devnet only, memo-only policy)");
    }
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!(
        "AI Trading Studio API listening on http://{addr} (demo mode, live trading disabled)"
    );
    axum::serve(listener, router(app))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests;
