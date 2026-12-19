//! Network adapters. Everything here is **off by default**: the API only
//! constructs these when the operator opts in through configuration
//! (`MARKET_DATA_PROVIDER=geckoterminal`, `SOLANA_RPC_URL`,
//! `SIGNER_PROVIDER=devnet-sandbox`). None of them is on the engine's hot
//! path: polling, RPC and signing all run in background tasks or request
//! handlers, and the engine only ever sees normalized `MarketEvent`s.
//!
//! - [`gecko`]: GeckoTerminal public API (no key), rate-limited.
//! - [`solana`]: read-only Solana JSON-RPC client plus the few write calls
//!   the devnet sandbox needs (`sendTransaction`, `requestAirdrop`), which
//!   the signer only issues after verifying the cluster is devnet.
//! - [`signer`]: devnet-only sandbox signer with a deny-by-default
//!   transaction policy. It cannot sign for mainnet.

pub mod gecko;
pub mod signer;
pub mod solana;

use std::time::Duration;

pub const USER_AGENT: &str = concat!("ai-trading-studio/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone, PartialEq)]
pub enum AdapterError {
    /// Transport failure, timeout or non-success HTTP status.
    Http(String),
    /// The provider answered, but not in the documented shape.
    Decode(String),
    /// JSON-RPC error object returned by the node.
    Rpc { code: i64, message: String },
    /// Local rate limiter refused the call (no request was sent).
    RateLimited { retry_after_ms: u64 },
    /// The provider answered HTTP 429.
    ProviderRateLimited { retry_after_ms: u64 },
    /// Input refused before any request was made.
    Invalid(String),
}

impl std::fmt::Display for AdapterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AdapterError::Http(m) => write!(f, "provider request failed: {m}"),
            AdapterError::Decode(m) => write!(f, "unexpected provider response: {m}"),
            AdapterError::Rpc { code, message } => write!(f, "RPC error {code}: {message}"),
            AdapterError::RateLimited { retry_after_ms } => {
                write!(
                    f,
                    "local request budget used; retry in {} s",
                    retry_after_ms.div_ceil(1000)
                )
            }
            AdapterError::ProviderRateLimited { retry_after_ms } => {
                write!(
                    f,
                    "provider rate limit (HTTP 429); retry in {} s",
                    retry_after_ms.div_ceil(1000)
                )
            }
            AdapterError::Invalid(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for AdapterError {}

pub type AdapterResult<T> = Result<T, AdapterError>;

/// Retry-After (seconds) from a 429 response, bounded to [15 s, 120 s].
pub(crate) fn retry_after_ms(res: &reqwest::Response, default_ms: u64) -> u64 {
    res.headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map(|s| s * 1000)
        .unwrap_or(default_ms)
        .clamp(15_000, 120_000)
}

/// Shared HTTP client: bounded timeouts, a generic user agent (no personal
/// details), system trust roots, and the process proxy settings.
pub fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(12))
        .pool_idle_timeout(Duration::from_secs(60))
        .build()
        .expect("http client")
}

/// Redact credentials from a URL before it is shown or logged: drops any
/// userinfo and query string (some RPC providers put API keys there).
pub fn redact_url(url: &str) -> String {
    let (scheme, rest) = url.split_once("://").unwrap_or(("", url));
    let host_path = rest.rsplit_once('@').map(|(_, h)| h).unwrap_or(rest);
    let host_path = host_path.split(['?', '#']).next().unwrap_or("");
    let host = host_path.split('/').next().unwrap_or("");
    let has_path = host_path.len() > host.len() + 1;
    let redacted = rest.contains('@') || url.contains('?') || has_path;
    if scheme.is_empty() {
        return host.to_string();
    }
    if redacted {
        format!("{scheme}://{host}/…")
    } else {
        format!("{scheme}://{host}")
    }
}

/// A send error in plain words, naming only the host (never the path or query, which may
/// carry a key).
pub(crate) fn send_error(e: reqwest::Error, url: &str) -> AdapterError {
    let host = redact_url(url);
    let host = host
        .split("://")
        .nth(1)
        .unwrap_or(&host)
        .trim_end_matches("/…");
    let why = if e.is_timeout() {
        "timed out".to_string()
    } else if e.is_connect() || e.is_request() {
        "could not connect (offline, DNS, firewall or proxy?)".to_string()
    } else {
        e.without_url().to_string()
    };
    AdapterError::Http(format!("{host}: {why}"))
}

/// Base58 Solana address check (32-byte key). Used before any address is
/// placed in a URL path or RPC call.
pub fn is_solana_address(s: &str) -> bool {
    (32..=44).contains(&s.len())
        && bs58::decode(s)
            .into_vec()
            .map(|v| v.len() == 32)
            .unwrap_or(false)
}

/// Sliding-window limiter shared by every caller of one provider.
pub struct RateLimiter {
    max: usize,
    window: Duration,
    hits: std::sync::Mutex<std::collections::VecDeque<std::time::Instant>>,
}

impl RateLimiter {
    pub fn new(max: usize, window: Duration) -> Self {
        RateLimiter {
            max,
            window,
            hits: std::sync::Mutex::new(Default::default()),
        }
    }

    pub fn try_acquire(&self) -> Result<(), u64> {
        let now = std::time::Instant::now();
        let mut h = self.hits.lock().unwrap();
        while h
            .front()
            .is_some_and(|t| now.duration_since(*t) >= self.window)
        {
            h.pop_front();
        }
        if h.len() >= self.max {
            let wait = self.window - now.duration_since(*h.front().unwrap());
            return Err(wait.as_millis() as u64 + 1);
        }
        h.push_back(now);
        Ok(())
    }

    pub fn used(&self) -> usize {
        let now = std::time::Instant::now();
        self.hits
            .lock()
            .unwrap()
            .iter()
            .filter(|t| now.duration_since(**t) < self.window)
            .count()
    }

    pub fn max(&self) -> usize {
        self.max
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_keys_in_urls() {
        assert_eq!(
            redact_url("https://api.devnet.solana.com"),
            "https://api.devnet.solana.com"
        );
        assert_eq!(
            redact_url("https://rpc.example.com/?api-key=SECRET"),
            "https://rpc.example.com/…"
        );
        assert_eq!(
            redact_url("https://user:pw@rpc.example.com/v1/SECRET"),
            "https://rpc.example.com/…"
        );
        assert!(!redact_url("https://x.io/abc?k=SECRET").contains("SECRET"));
    }

    #[test]
    fn address_validation() {
        assert!(is_solana_address(
            "9WTHZuyJwCXwxKaunPaowBwv3iFdBGeEuBS9GykLPHmp"
        ));
        assert!(is_solana_address("11111111111111111111111111111111"));
        assert!(!is_solana_address("../../etc/passwd"));
        assert!(!is_solana_address("0OIl"));
        assert!(!is_solana_address(""));
    }

    #[test]
    fn limiter_bounds_calls() {
        let l = RateLimiter::new(2, Duration::from_secs(60));
        assert!(l.try_acquire().is_ok());
        assert!(l.try_acquire().is_ok());
        assert!(l.try_acquire().is_err());
        assert_eq!(l.used(), 2);
    }
}
