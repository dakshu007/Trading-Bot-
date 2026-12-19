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

/// Which flavour of the GeckoTerminal data the client talks to. The paths and the JSON:API
/// response format are the same; the keyed CoinGecko plans serve them under `/onchain` with a
/// key header and a higher request budget.
///
/// The CoinGecko URLs, header names and budgets below were NOT verified against live
/// responses in this build (the build environment cannot reach CoinGecko). The settings API
/// therefore makes one real request before applying a keyed plan and refuses it on failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Plan {
    /// api.geckoterminal.com, no key.
    Public,
    /// CoinGecko free "Demo" key.
    CoingeckoDemo,
    /// CoinGecko paid key.
    CoingeckoPro,
}

impl Plan {
    pub fn endpoint(self) -> &'static str {
        match self {
            Plan::Public => DEFAULT_ENDPOINT,
            Plan::CoingeckoDemo => "https://api.coingecko.com/api/v3/onchain",
            Plan::CoingeckoPro => "https://pro-api.coingecko.com/api/v3/onchain",
        }
    }
    pub fn key_header(self) -> Option<&'static str> {
        match self {
            Plan::Public => None,
            Plan::CoingeckoDemo => Some("x-cg-demo-api-key"),
            Plan::CoingeckoPro => Some("x-cg-pro-api-key"),
        }
    }
    /// Our own conservative request budget per minute (below the provider's stated limit).
    pub fn rate_per_min(self) -> usize {
        match self {
            Plan::Public => DEFAULT_RATE_PER_MIN,
            Plan::CoingeckoDemo => 24,
            Plan::CoingeckoPro => 120,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Plan::Public => "GeckoTerminal public API (no key)",
            Plan::CoingeckoDemo => "CoinGecko API · Demo key",
            Plan::CoingeckoPro => "CoinGecko API · paid key",
        }
    }
}

/// An API key that never prints: `Debug`/`Display` show only that a key is set.
#[derive(Clone)]
pub struct ApiKey(String);

impl ApiKey {
    /// Accepts 8–200 characters of `[A-Za-z0-9_-]`; anything else is refused unseen.
    pub fn parse(raw: &str) -> AdapterResult<Self> {
        let k = raw.trim();
        if k.len() < 8
            || k.len() > 200
            || !k
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(AdapterError::Invalid(
                "API key must be 8–200 letters, digits, '-' or '_'".into(),
            ));
        }
        Ok(ApiKey(k.to_string()))
    }
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ApiKey(<redacted>)")
    }
}

pub struct GeckoClient {
    base: String,
    http: reqwest::Client,
    plan: Plan,
    key: Option<ApiKey>,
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
            plan: Plan::Public,
            key: None,
            limiter: RateLimiter::new(rate_per_min.max(1), Duration::from_secs(60)),
        })
    }

    /// A client for one plan. Keyed plans require a key; the public plan refuses one.
    pub fn for_plan(plan: Plan, key: Option<ApiKey>) -> AdapterResult<Self> {
        match (plan.key_header(), &key) {
            (Some(_), None) => {
                return Err(AdapterError::Invalid(format!(
                    "{} needs an API key",
                    plan.label()
                )))
            }
            (None, Some(_)) => {
                return Err(AdapterError::Invalid(
                    "the public GeckoTerminal API takes no key".into(),
                ))
            }
            _ => {}
        }
        let mut c = GeckoClient::new(Some(plan.endpoint()), plan.rate_per_min())?;
        c.plan = plan;
        c.key = key;
        Ok(c)
    }

    pub fn plan(&self) -> Plan {
        self.plan
    }

    pub fn has_key(&self) -> bool {
        self.key.is_some()
    }

    pub fn endpoint_redacted(&self) -> String {
        redact_url(&self.base)
    }

    async fn get(&self, path: &str, query: &[(&str, &str)]) -> AdapterResult<GtDoc> {
        self.limiter
            .try_acquire()
            .map_err(|ms| AdapterError::RateLimited { retry_after_ms: ms })?;
        let req = self
            .http
            .get(format!("{}{path}", self.base))
            .query(query)
            .header("Accept", "application/json;version=20230302");
        let req = match (self.plan.key_header(), &self.key) {
            (Some(h), Some(k)) => req.header(h, k.expose()),
            _ => req,
        };
        let res = req.send().await.map_err(|e| send_error(e, &self.base))?;
        let status = res.status();
        if status.as_u16() == 401 || status.as_u16() == 403 {
            return Err(AdapterError::Http(format!(
                "HTTP {status}: the provider refused the request (check the API key and plan)"
            )));
        }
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
    fn keys_never_print_and_plans_need_the_right_key() {
        let k = ApiKey::parse("CG-abcdefgh12345678").unwrap();
        assert_eq!(format!("{k:?}"), "ApiKey(<redacted>)");
        assert!(ApiKey::parse("short").is_err());
        assert!(ApiKey::parse("has space inside x").is_err());
        assert!(ApiKey::parse("bad\"quote\"chars").is_err());
        assert!(GeckoClient::for_plan(Plan::CoingeckoDemo, None).is_err());
        assert!(GeckoClient::for_plan(Plan::Public, Some(k.clone())).is_err());
        let c = GeckoClient::for_plan(Plan::CoingeckoDemo, Some(k)).unwrap();
        assert!(c.has_key());
        assert_eq!(c.limiter.max(), Plan::CoingeckoDemo.rate_per_min());
        assert!(c
            .endpoint_redacted()
            .starts_with("https://api.coingecko.com"));
    }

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
