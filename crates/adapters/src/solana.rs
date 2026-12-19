//! Minimal Solana JSON-RPC client. Read calls are used for network health
//! and wallet watching. The only write calls (`sendTransaction`,
//! `requestAirdrop`) are reachable solely through the devnet sandbox signer,
//! which first verifies the cluster by genesis hash.

use crate::*;
use serde::Serialize;
use serde_json::{json, Value};

pub const DEVNET_GENESIS: &str = "EtWTRABZaYq6iMfeYKouRu166VU2xqa1wcaWoxPkrZBG";
pub const MAINNET_GENESIS: &str = "5eykt4UsFv8P8NJdTREpY1vzqKqZKvdpKuc147dw2N9d";
pub const TESTNET_GENESIS: &str = "4uhcVJyU9pJkvQyS88uRDiswHXSCkY3zQawwpjk2NsNY";
pub const DEFAULT_DEVNET_RPC: &str = "https://api.devnet.solana.com";
/// Public mainnet endpoint (rate-limited; read-only use only).
pub const DEFAULT_MAINNET_RPC: &str = "https://api.mainnet-beta.solana.com";
pub const TOKEN_PROGRAM: &str = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";
pub const TOKEN_2022_PROGRAM: &str = "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Cluster {
    Mainnet,
    Devnet,
    Testnet,
    Unknown,
}

impl Cluster {
    pub fn from_genesis(h: &str) -> Cluster {
        match h {
            MAINNET_GENESIS => Cluster::Mainnet,
            DEVNET_GENESIS => Cluster::Devnet,
            TESTNET_GENESIS => Cluster::Testnet,
            _ => Cluster::Unknown,
        }
    }
}

pub struct SolanaRpc {
    url: String,
    http: reqwest::Client,
    pub limiter: RateLimiter,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenHolding {
    pub mint: String,
    pub program: String,
    pub amount_atomic: String,
    pub decimals: u32,
    pub ui_amount: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignatureStatus {
    pub slot: u64,
    pub confirmation_status: Option<String>,
    pub err: Option<Value>,
}

impl SolanaRpc {
    pub fn new(url: &str) -> AdapterResult<Self> {
        let url = url.trim();
        if !url.starts_with("https://")
            && !url.starts_with("http://127.0.0.1")
            && !url.starts_with("http://localhost")
        {
            return Err(AdapterError::Invalid(
                "Solana RPC URL must be https:// (or a localhost test validator)".into(),
            ));
        }
        Ok(SolanaRpc {
            url: url.to_string(),
            http: http_client(),
            // Public endpoints allow ~100 req/10 s; stay far below.
            limiter: RateLimiter::new(60, Duration::from_secs(60)),
        })
    }

    pub fn url_redacted(&self) -> String {
        redact_url(&self.url)
    }

    /// Crate-private: callers outside this crate get typed read methods only,
    /// so no other crate can reach `sendTransaction` through a raw call.
    pub(crate) async fn call(&self, method: &str, params: Value) -> AdapterResult<Value> {
        self.limiter
            .try_acquire()
            .map_err(|ms| AdapterError::RateLimited { retry_after_ms: ms })?;
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        let res = self
            .http
            .post(&self.url)
            .json(&body)
            .send()
            .await
            .map_err(|e| send_error(e, &self.url))?;
        let status = res.status();
        if status.as_u16() == 429 {
            return Err(AdapterError::ProviderRateLimited {
                retry_after_ms: retry_after_ms(&res, 10_000),
            });
        }
        if !status.is_success() {
            return Err(AdapterError::Http(format!("HTTP {status}")));
        }
        let v: Value = res
            .json()
            .await
            .map_err(|e| AdapterError::Decode(e.without_url().to_string()))?;
        if let Some(err) = v.get("error") {
            return Err(AdapterError::Rpc {
                code: err.get("code").and_then(|c| c.as_i64()).unwrap_or(0),
                message: err
                    .get("message")
                    .and_then(|m| m.as_str())
                    .unwrap_or("unknown")
                    .chars()
                    .take(300)
                    .collect(),
            });
        }
        v.get("result")
            .cloned()
            .ok_or_else(|| AdapterError::Decode("missing result".into()))
    }

    fn str_of(v: Value, what: &str) -> AdapterResult<String> {
        v.as_str()
            .map(|s| s.to_string())
            .ok_or_else(|| AdapterError::Decode(format!("{what} is not a string")))
    }

    pub async fn genesis_hash(&self) -> AdapterResult<String> {
        Self::str_of(
            self.call("getGenesisHash", json!([])).await?,
            "genesis hash",
        )
    }

    pub async fn cluster(&self) -> AdapterResult<Cluster> {
        Ok(Cluster::from_genesis(&self.genesis_hash().await?))
    }

    /// `Ok(None)` when healthy; `Ok(Some(reason))` when the node reports
    /// itself unhealthy (an RPC error from getHealth).
    pub async fn health(&self) -> AdapterResult<Option<String>> {
        match self.call("getHealth", json!([])).await {
            Ok(_) => Ok(None),
            Err(AdapterError::Rpc { message, .. }) => Ok(Some(message)),
            Err(e) => Err(e),
        }
    }

    pub async fn version(&self) -> AdapterResult<String> {
        let v = self.call("getVersion", json!([])).await?;
        Ok(v.get("solana-core")
            .and_then(|x| x.as_str())
            .unwrap_or("unknown")
            .to_string())
    }

    pub async fn slot(&self) -> AdapterResult<u64> {
        self.call("getSlot", json!([{"commitment": "confirmed"}]))
            .await?
            .as_u64()
            .ok_or_else(|| AdapterError::Decode("slot".into()))
    }

    /// Lamports at `confirmed` commitment, with the context slot.
    pub async fn balance(&self, address: &str) -> AdapterResult<(u64, u64)> {
        if !is_solana_address(address) {
            return Err(AdapterError::Invalid("invalid address".into()));
        }
        let v = self
            .call("getBalance", json!([address, {"commitment": "confirmed"}]))
            .await?;
        let lamports = v
            .get("value")
            .and_then(|x| x.as_u64())
            .ok_or_else(|| AdapterError::Decode("balance".into()))?;
        let slot = v
            .get("context")
            .and_then(|c| c.get("slot"))
            .and_then(|s| s.as_u64())
            .unwrap_or(0);
        Ok((lamports, slot))
    }

    /// SPL token balances (classic Token and Token-2022), jsonParsed.
    pub async fn token_holdings(&self, owner: &str) -> AdapterResult<Vec<TokenHolding>> {
        if !is_solana_address(owner) {
            return Err(AdapterError::Invalid("invalid address".into()));
        }
        let mut out = Vec::new();
        for program in [TOKEN_PROGRAM, TOKEN_2022_PROGRAM] {
            let v = self
                .call(
                    "getTokenAccountsByOwner",
                    json!([owner, {"programId": program}, {"encoding": "jsonParsed", "commitment": "confirmed"}]),
                )
                .await?;
            for acc in v
                .get("value")
                .and_then(|x| x.as_array())
                .into_iter()
                .flatten()
            {
                let info = &acc["account"]["data"]["parsed"]["info"];
                let ta = &info["tokenAmount"];
                let (Some(mint), Some(amount), Some(dec)) = (
                    info["mint"].as_str(),
                    ta["amount"].as_str(),
                    ta["decimals"].as_u64(),
                ) else {
                    continue;
                };
                if amount == "0" {
                    continue;
                }
                out.push(TokenHolding {
                    mint: mint.to_string(),
                    program: if program == TOKEN_PROGRAM {
                        "token"
                    } else {
                        "token-2022"
                    }
                    .into(),
                    amount_atomic: amount.to_string(),
                    decimals: dec as u32,
                    ui_amount: ta["uiAmountString"].as_str().unwrap_or("").to_string(),
                });
                if out.len() >= 200 {
                    return Ok(out);
                }
            }
        }
        Ok(out)
    }

    pub async fn latest_blockhash(&self) -> AdapterResult<(String, u64)> {
        let v = self
            .call("getLatestBlockhash", json!([{"commitment": "confirmed"}]))
            .await?;
        let bh = v["value"]["blockhash"]
            .as_str()
            .ok_or_else(|| AdapterError::Decode("blockhash".into()))?;
        let last_valid = v["value"]["lastValidBlockHeight"].as_u64().unwrap_or(0);
        Ok((bh.to_string(), last_valid))
    }

    pub async fn block_height(&self) -> AdapterResult<u64> {
        self.call("getBlockHeight", json!([{"commitment": "confirmed"}]))
            .await?
            .as_u64()
            .ok_or_else(|| AdapterError::Decode("block height".into()))
    }

    /// Crate-private: only the devnet signer may submit.
    pub(crate) async fn send_transaction_b64(&self, tx_b64: &str) -> AdapterResult<String> {
        Self::str_of(
            self.call(
                "sendTransaction",
                json!([tx_b64, {"encoding": "base64", "preflightCommitment": "confirmed", "maxRetries": 3}]),
            )
            .await?,
            "signature",
        )
    }

    /// Crate-private: only the devnet signer may request airdrops.
    pub(crate) async fn request_airdrop(
        &self,
        address: &str,
        lamports: u64,
    ) -> AdapterResult<String> {
        Self::str_of(
            self.call(
                "requestAirdrop",
                json!([address, lamports, {"commitment": "confirmed"}]),
            )
            .await?,
            "signature",
        )
    }

    /// Simulate (never broadcast) a signed transaction with signature
    /// verification on. Returns the simulation `err` (null on success) and logs.
    pub async fn simulate_b64(&self, tx_b64: &str) -> AdapterResult<(Value, Vec<String>)> {
        let v = self
            .call(
                "simulateTransaction",
                json!([tx_b64, {"encoding": "base64", "sigVerify": true, "commitment": "confirmed"}]),
            )
            .await?;
        let logs = v["value"]["logs"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        Ok((v["value"]["err"].clone(), logs))
    }

    pub async fn signature_status(&self, sig: &str) -> AdapterResult<Option<SignatureStatus>> {
        let v = self
            .call(
                "getSignatureStatuses",
                json!([[sig], {"searchTransactionHistory": true}]),
            )
            .await?;
        let s = &v["value"][0];
        if s.is_null() {
            return Ok(None);
        }
        Ok(Some(SignatureStatus {
            slot: s["slot"].as_u64().unwrap_or(0),
            confirmation_status: s["confirmationStatus"].as_str().map(|x| x.to_string()),
            err: (!s["err"].is_null()).then(|| s["err"].clone()),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn genesis_classification() {
        assert_eq!(Cluster::from_genesis(DEVNET_GENESIS), Cluster::Devnet);
        assert_eq!(Cluster::from_genesis(MAINNET_GENESIS), Cluster::Mainnet);
        assert_eq!(Cluster::from_genesis("x"), Cluster::Unknown);
    }

    #[test]
    fn refuses_plain_http_remote() {
        assert!(SolanaRpc::new("http://rpc.example.com").is_err());
        assert!(SolanaRpc::new("https://api.devnet.solana.com").is_ok());
        assert!(SolanaRpc::new("http://127.0.0.1:8899").is_ok());
    }

    /// Real network call. Run with: cargo test -p studio-adapters -- --ignored
    #[tokio::test]
    #[ignore]
    async fn live_devnet_read_contract() {
        let rpc = SolanaRpc::new(DEFAULT_DEVNET_RPC).unwrap();
        assert_eq!(rpc.cluster().await.unwrap(), Cluster::Devnet);
        assert!(rpc.slot().await.unwrap() > 0);
        let (bh, _) = rpc.latest_blockhash().await.unwrap();
        assert!(is_solana_address(&bh));
    }
}
