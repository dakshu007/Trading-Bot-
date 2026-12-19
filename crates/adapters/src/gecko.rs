//! GeckoTerminal public API client (no API key). Read-only market data.
//! The free tier is rate-limited per IP (documented at about 30 calls/min,
//! enforced lower in practice: we observed HTTP 429 at 24/min). We budget
//! 10 calls/minute with one limiter shared by the explorer, reserve refresh
//! and every live session, and back off on 429.

use crate::*;
use studio_market_data::live::GtDoc;

pub const DEFAULT_ENDPOINT: &str = "https://api.geckoterminal.com/api/v2";
pub const DEFAULT_RATE_PER_MIN: usize = 10;
/// Accepted by `/pools/multi`.
pub const MAX_MULTI: usize = 30;

pub struct GeckoClient {
    base: String,
    http: reqwest::Client,
    pub limiter: RateLimiter,
}

impl GeckoClient {
    pub fn new(endpoint: Option<&str>, rate_per_min: usize) -> AdapterResult<Self> {
        let base = endpoint
            .filter(|e| !e.trim().is_empty())
            .unwrap_or(DEFAULT_ENDPOINT)
            .trim_end_matches('/')
            .to_string();
        if !base.starts_with("https://") {
            return Err(AdapterError::Invalid(
                "MARKET_DATA_ENDPOINT must be an https:// URL".into(),
            ));
        }
        Ok(GeckoClient {
            base,
            http: http_client(),
            limiter: RateLimiter::new(rate_per_min.max(1), Duration::from_secs(60)),
        })
    }

    pub fn endpoint_redacted(&self) -> String {
        redact_url(&self.base)
    }

    async fn get(&self, path: &str, query: &[(&str, &str)]) -> AdapterResult<GtDoc> {
        self.limiter
            .try_acquire()
            .map_err(|ms| AdapterError::RateLimited { retry_after_ms: ms })?;
        let res = self
            .http
            .get(format!("{}{path}", self.base))
            .query(query)
            .header("Accept", "application/json;version=20230302")
            .send()
            .await
            .map_err(|e| AdapterError::Http(e.without_url().to_string()))?;
        let status = res.status();
        if status.as_u16() == 429 {
            return Err(AdapterError::ProviderRateLimited {
                retry_after_ms: retry_after_ms(&res, 30_000),
            });
        }
        if !status.is_success() {
            return Err(AdapterError::Http(format!("HTTP {status}")));
        }
        let bytes = res
            .bytes()
            .await
            .map_err(|e| AdapterError::Http(e.without_url().to_string()))?;
        if bytes.len() > 4 * 1024 * 1024 {
            return Err(AdapterError::Decode("response larger than 4 MiB".into()));
        }
        serde_json::from_slice(&bytes).map_err(|e| AdapterError::Decode(e.to_string()))
    }

    /// Trending Solana pools with tokens and dex included.
    pub async fn trending(&self) -> AdapterResult<GtDoc> {
        self.get(
            "/networks/solana/trending_pools",
            &[("page", "1"), ("include", "base_token,quote_token,dex")],
        )
        .await
    }

    /// Pool search by name, symbol or address.
    pub async fn search(&self, q: &str) -> AdapterResult<GtDoc> {
        let q: String = q
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
            .take(64)
            .collect();
        if q.trim().is_empty() {
            return Err(AdapterError::Invalid("empty search".into()));
        }
        self.get(
            "/search/pools",
            &[
                ("query", q.trim()),
                ("network", "solana"),
                ("include", "base_token,quote_token,dex"),
            ],
        )
        .await
    }

    /// Current state of up to 30 pools in one call.
    pub async fn pools(&self, addresses: &[String]) -> AdapterResult<GtDoc> {
        if addresses.is_empty() || addresses.len() > MAX_MULTI {
            return Err(AdapterError::Invalid("1-30 pool addresses".into()));
        }
        if !addresses.iter().all(|a| is_solana_address(a)) {
            return Err(AdapterError::Invalid("invalid pool address".into()));
        }
        self.get(
            &format!("/networks/solana/pools/multi/{}", addresses.join(",")),
            &[("include", "base_token,quote_token,dex")],
        )
        .await
    }

    /// The latest trades (≤300, newest first) for one pool.
    pub async fn trades(&self, pool: &str) -> AdapterResult<GtDoc> {
        if !is_solana_address(pool) {
            return Err(AdapterError::Invalid("invalid pool address".into()));
        }
        self.get(&format!("/networks/solana/pools/{pool}/trades"), &[])
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_plain_http_endpoint() {
        assert!(GeckoClient::new(Some("http://example.com"), 10).is_err());
        assert!(GeckoClient::new(None, 10).is_ok());
    }

    #[tokio::test]
    async fn rejects_bad_addresses_before_any_request() {
        let c = GeckoClient::new(None, 10).unwrap();
        assert!(matches!(
            c.trades("../../x").await,
            Err(AdapterError::Invalid(_))
        ));
        assert!(matches!(
            c.pools(&["nope".into()]).await,
            Err(AdapterError::Invalid(_))
        ));
        assert_eq!(c.limiter.used(), 0);
    }

    /// Real network call. Run with: cargo test -p studio-adapters -- --ignored
    #[tokio::test]
    #[ignore]
    async fn live_trending_contract() {
        let c = GeckoClient::new(None, 10).unwrap();
        let doc = c.trending().await.unwrap();
        let pools = studio_market_data::live::parse_pools(&doc);
        assert!(!pools.is_empty());
        let p = pools.iter().find(|p| p.supported).unwrap();
        let tr = c.trades(&p.pool_address).await.unwrap();
        let (t, _) = studio_market_data::live::parse_trades(&tr);
        assert!(!t.is_empty());
    }
}
