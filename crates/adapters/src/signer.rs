//! Devnet-only sandbox signer.
//!
//! Purpose: rehearse the real `sign → submit → observe → finalize` path on a
//! public test network, with a throwaway key, without any real funds. It is
//! deliberately incapable of anything else:
//!
//! - **Cluster gate:** before signing, submitting or requesting an airdrop
//!   it asks the RPC node for its genesis hash and refuses unless it is the
//!   devnet genesis. A mainnet URL cannot be used by mistake.
//! - **Deny-by-default transaction policy:** it signs only legacy messages
//!   with exactly one signer (its own key as fee payer), no writable account
//!   other than the fee payer, and instructions for the SPL Memo program
//!   only. No transfers, no token instructions, no unknown programs.
//! - **Authorization gate:** the caller's gate (emergency stop, deployment
//!   rehearsed, never live mode) is re-checked immediately before signing.
//! - **Key handling:** a generated keypair kept in the local data directory
//!   (file mode 0600, solana-cli format). The secret is never returned by
//!   any API, logged, or sent to a model. Importing keys is not supported.
//! - **No blind resubmission:** if confirmation is not observed in time the
//!   attempt becomes `reconciliation_required`; a new attempt is never
//!   generated automatically.

use crate::solana::{SolanaRpc, DEVNET_GENESIS};
use crate::*;
use base64::Engine as _;
use ed25519_dalek::{Signer as _, SigningKey, Verifier as _};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use studio_domain::sha256_prefixed;

pub const MEMO_PROGRAM: &str = "MemoSq4gqABAXKb96qnH8TysNcWxMyWCqXgDLGmfcHr";
pub const SYSTEM_PROGRAM: &str = "11111111111111111111111111111111";
pub const FEE_PER_SIGNATURE: u64 = 5_000;
pub const MAX_MEMO_BYTES: usize = 200;
pub const MAX_AIRDROP_LAMPORTS: u64 = 1_000_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    NotDevnet,
    LiveModeRefused,
    EmergencyStop,
    DeploymentNotRehearsed,
    MalformedMessage,
    VersionedMessageUnsupported,
    SignerCountNotOne,
    FeePayerNotSigner,
    UnexpectedWritableAccount,
    ProgramNotAllowed,
    MemoInvalid,
    InsufficientDevnetSol,
}

impl Refusal {
    pub fn message(&self) -> &'static str {
        match self {
            Refusal::NotDevnet => "The RPC endpoint is not Solana devnet (genesis hash mismatch). The sandbox signer only signs for devnet.",
            Refusal::LiveModeRefused => "Live mode is refused by the sandbox signer unconditionally.",
            Refusal::EmergencyStop => "Workspace emergency stop is engaged: signing is blocked.",
            Refusal::DeploymentNotRehearsed => "Only a deployment that completed a rehearsal review can be used for a devnet rehearsal.",
            Refusal::MalformedMessage => "Transaction message could not be decoded.",
            Refusal::VersionedMessageUnsupported => "Versioned (v0) messages are not accepted by the sandbox policy.",
            Refusal::SignerCountNotOne => "Exactly one signer (the sandbox key) is allowed.",
            Refusal::FeePayerNotSigner => "The fee payer must be the sandbox key.",
            Refusal::UnexpectedWritableAccount => "No writable account other than the sandbox fee payer is allowed.",
            Refusal::ProgramNotAllowed => "Only the SPL Memo program is allowed; transfers and other programs are refused.",
            Refusal::MemoInvalid => "Memo must be 1-200 bytes of printable UTF-8.",
            Refusal::InsufficientDevnetSol => "The sandbox key has too little devnet SOL for the fee. Request a devnet airdrop or use faucet.solana.com.",
        }
    }
}

// ------------------------------------------------------------ wire format

fn put_compact(out: &mut Vec<u8>, mut n: usize) {
    loop {
        let mut b = (n & 0x7f) as u8;
        n >>= 7;
        if n != 0 {
            b |= 0x80;
        }
        out.push(b);
        if n == 0 {
            break;
        }
    }
}

fn get_compact(b: &[u8], i: &mut usize) -> Option<usize> {
    let mut n = 0usize;
    for shift in [0, 7, 14] {
        let x = *b.get(*i)?;
        *i += 1;
        n |= ((x & 0x7f) as usize) << shift;
        if x & 0x80 == 0 {
            return Some(n);
        }
    }
    None
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledIx {
    pub program_idx: u8,
    pub accounts: Vec<u8>,
    pub data: Vec<u8>,
}

/// Legacy Solana message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    /// [required signatures, readonly signed, readonly unsigned]
    pub header: [u8; 3],
    pub keys: Vec<[u8; 32]>,
    pub blockhash: [u8; 32],
    pub ixs: Vec<CompiledIx>,
}

impl Message {
    pub fn encode(&self) -> Vec<u8> {
        let mut o = Vec::with_capacity(256);
        o.extend_from_slice(&self.header);
        put_compact(&mut o, self.keys.len());
        for k in &self.keys {
            o.extend_from_slice(k);
        }
        o.extend_from_slice(&self.blockhash);
        put_compact(&mut o, self.ixs.len());
        for ix in &self.ixs {
            o.push(ix.program_idx);
            put_compact(&mut o, ix.accounts.len());
            o.extend_from_slice(&ix.accounts);
            put_compact(&mut o, ix.data.len());
            o.extend_from_slice(&ix.data);
        }
        o
    }

    pub fn decode(b: &[u8]) -> Result<Message, Refusal> {
        if b.first().is_some_and(|x| x & 0x80 != 0) {
            return Err(Refusal::VersionedMessageUnsupported);
        }
        let m = Refusal::MalformedMessage;
        let mut i = 0;
        let header: [u8; 3] = b.get(0..3).ok_or(m)?.try_into().map_err(|_| m)?;
        i += 3;
        let nk = get_compact(b, &mut i).ok_or(m)?;
        if nk == 0 || nk > 64 {
            return Err(m);
        }
        let mut keys = Vec::with_capacity(nk);
        for _ in 0..nk {
            keys.push(b.get(i..i + 32).ok_or(m)?.try_into().map_err(|_| m)?);
            i += 32;
        }
        let blockhash = b.get(i..i + 32).ok_or(m)?.try_into().map_err(|_| m)?;
        i += 32;
        let ni = get_compact(b, &mut i).ok_or(m)?;
        if ni > 16 {
            return Err(m);
        }
        let mut ixs = Vec::with_capacity(ni);
        for _ in 0..ni {
            let program_idx = *b.get(i).ok_or(m)?;
            i += 1;
            let na = get_compact(b, &mut i).ok_or(m)?;
            let accounts = b.get(i..i + na).ok_or(m)?.to_vec();
            i += na;
            let nd = get_compact(b, &mut i).ok_or(m)?;
            let data = b.get(i..i + nd).ok_or(m)?.to_vec();
            i += nd;
            if program_idx as usize >= nk || accounts.iter().any(|a| *a as usize >= nk) {
                return Err(m);
            }
            ixs.push(CompiledIx {
                program_idx,
                accounts,
                data,
            });
        }
        if i != b.len() {
            return Err(m);
        }
        Ok(Message {
            header,
            keys,
            blockhash,
            ixs,
        })
    }

    fn is_writable(&self, idx: usize) -> bool {
        let n = self.keys.len();
        let (sig, ro_signed, ro_unsigned) = (
            self.header[0] as usize,
            self.header[1] as usize,
            self.header[2] as usize,
        );
        if idx < sig {
            idx < sig.saturating_sub(ro_signed)
        } else {
            idx < n.saturating_sub(ro_unsigned)
        }
    }
}

pub fn decode_pubkey(s: &str) -> Option<[u8; 32]> {
    bs58::decode(s).into_vec().ok()?.try_into().ok()
}

/// Memo-only message: fee payer = signer (writable, signed), Memo program
/// (readonly, unsigned). The memo instruction lists the signer so the Memo
/// program verifies the signature.
pub fn memo_message(signer: &[u8; 32], blockhash: &[u8; 32], memo: &str) -> Message {
    Message {
        header: [1, 0, 1],
        keys: vec![*signer, decode_pubkey(MEMO_PROGRAM).unwrap()],
        blockhash: *blockhash,
        ixs: vec![CompiledIx {
            program_idx: 1,
            accounts: vec![0],
            data: memo.as_bytes().to_vec(),
        }],
    }
}

/// The deny-by-default policy. Pure function, unit-tested per refusal.
pub fn inspect(msg: &Message, signer: &[u8; 32]) -> Result<(), Refusal> {
    if msg.header[0] != 1 || msg.header[1] != 0 {
        return Err(Refusal::SignerCountNotOne);
    }
    if msg.keys[0] != *signer {
        return Err(Refusal::FeePayerNotSigner);
    }
    if (1..msg.keys.len()).any(|i| msg.is_writable(i)) {
        return Err(Refusal::UnexpectedWritableAccount);
    }
    let memo = decode_pubkey(MEMO_PROGRAM).unwrap();
    if msg.ixs.is_empty() {
        return Err(Refusal::MalformedMessage);
    }
    for ix in &msg.ixs {
        if msg.keys[ix.program_idx as usize] != memo {
            return Err(Refusal::ProgramNotAllowed);
        }
        let ok = !ix.data.is_empty()
            && ix.data.len() <= MAX_MEMO_BYTES
            && std::str::from_utf8(&ix.data)
                .map(|s| s.chars().all(|c| !c.is_control()))
                .unwrap_or(false);
        if !ok {
            return Err(Refusal::MemoInvalid);
        }
    }
    Ok(())
}

/// Authorization state re-checked immediately before signing.
#[derive(Clone, Copy, Debug)]
pub struct Gate {
    pub live_mode: bool,
    pub emergency: bool,
    pub deployment_rehearsed: bool,
}

impl Gate {
    pub fn check(&self) -> Result<(), Refusal> {
        if self.live_mode {
            return Err(Refusal::LiveModeRefused);
        }
        if self.emergency {
            return Err(Refusal::EmergencyStop);
        }
        if !self.deployment_rehearsed {
            return Err(Refusal::DeploymentNotRehearsed);
        }
        Ok(())
    }
}

// ----------------------------------------------------------------- signer

pub struct DevnetSigner {
    key: SigningKey,
    pub path: Option<PathBuf>,
}

impl std::fmt::Debug for DevnetSigner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DevnetSigner({})", self.pubkey())
    }
}

impl DevnetSigner {
    /// Load `path` (solana-cli 64-byte JSON array) or generate a new key.
    pub fn load_or_create(path: &Path) -> Result<Self, String> {
        if path.exists() {
            let raw = std::fs::read_to_string(path).map_err(|e| format!("read key: {e}"))?;
            let bytes: Vec<u8> = serde_json::from_str(&raw)
                .map_err(|_| "key file is not a 64-byte array".to_string())?;
            if bytes.len() != 64 {
                return Err("key file is not a 64-byte array".into());
            }
            let sk: [u8; 32] = bytes[..32].try_into().unwrap();
            let key = SigningKey::from_bytes(&sk);
            if key.verifying_key().to_bytes()[..] != bytes[32..] {
                return Err("key file public half does not match its secret".into());
            }
            return Ok(DevnetSigner {
                key,
                path: Some(path.to_path_buf()),
            });
        }
        let mut seed = [0u8; 32];
        getrandom::fill(&mut seed).map_err(|e| format!("rng: {e}"))?;
        let key = SigningKey::from_bytes(&seed);
        let mut full = seed.to_vec();
        full.extend_from_slice(&key.verifying_key().to_bytes());
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("create dir: {e}"))?;
        }
        write_private(path, serde_json::to_string(&full).unwrap().as_bytes())?;
        Ok(DevnetSigner {
            key,
            path: Some(path.to_path_buf()),
        })
    }

    /// In-memory key (tests only; never persisted).
    /// A random throwaway key that is never written to disk (in-memory mode).
    pub fn random_ephemeral() -> Result<Self, String> {
        let mut seed = [0u8; 32];
        getrandom::fill(&mut seed).map_err(|e| format!("rng: {e}"))?;
        Ok(Self::ephemeral(seed))
    }

    pub fn ephemeral(seed: [u8; 32]) -> Self {
        DevnetSigner {
            key: SigningKey::from_bytes(&seed),
            path: None,
        }
    }

    pub fn pubkey_bytes(&self) -> [u8; 32] {
        self.key.verifying_key().to_bytes()
    }

    pub fn pubkey(&self) -> String {
        bs58::encode(self.pubkey_bytes()).into_string()
    }

    /// Policy + gate, then sign. Returns the wire transaction bytes.
    pub fn sign_message(&self, message: &[u8], gate: &Gate) -> Result<(Vec<u8>, String), Refusal> {
        gate.check()?;
        let msg = Message::decode(message)?;
        inspect(&msg, &self.pubkey_bytes())?;
        let sig = self.key.sign(message);
        let mut tx = Vec::with_capacity(1 + 64 + message.len());
        put_compact(&mut tx, 1);
        tx.extend_from_slice(&sig.to_bytes());
        tx.extend_from_slice(message);
        Ok((tx, bs58::encode(sig.to_bytes()).into_string()))
    }

    pub fn verify(&self, message: &[u8], sig: &[u8; 64]) -> bool {
        self.key
            .verifying_key()
            .verify(message, &ed25519_dalek::Signature::from_bytes(sig))
            .is_ok()
    }

    async fn require_devnet(rpc: &SolanaRpc) -> Result<(), String> {
        match rpc.genesis_hash().await {
            Ok(h) if h == DEVNET_GENESIS => Ok(()),
            Ok(_) => Err(Refusal::NotDevnet.message().into()),
            Err(e) => Err(format!("Could not verify the cluster: {e}")),
        }
    }

    /// Devnet airdrop to the sandbox key (≤ 1 SOL). Faucets are rate-limited.
    pub async fn airdrop(&self, rpc: &SolanaRpc, lamports: u64) -> Result<String, String> {
        Self::require_devnet(rpc).await?;
        rpc.request_airdrop(&self.pubkey(), lamports.clamp(1, MAX_AIRDROP_LAMPORTS))
            .await
            .map_err(|e| format!("{e}. Devnet faucets are rate-limited; you can also fund this address at faucet.solana.com."))
    }

    /// Full rehearsal: verify devnet → check fee balance → build memo
    /// message → policy + gate → sign → submit → observe confirmation.
    /// `gate` is evaluated immediately before signing.
    pub async fn rehearse(
        &self,
        rpc: &SolanaRpc,
        memo: &str,
        gate: impl Fn() -> Gate,
    ) -> RehearsalRecord {
        let mut r = RehearsalRecord::new(self.pubkey(), memo);
        r.step(
            "intent_created",
            "Rehearsal intent recorded: one memo-only devnet transaction, no transfers.",
        );
        if let Err(e) = Self::require_devnet(rpc).await {
            r.block(Refusal::NotDevnet, &e);
            return r;
        }
        r.cluster_verified = true;
        match rpc.balance(&self.pubkey()).await {
            Ok((l, _)) if l >= FEE_PER_SIGNATURE * 2 => r.balance_before_lamports = Some(l),
            Ok((l, _)) => {
                r.balance_before_lamports = Some(l);
                r.block(
                    Refusal::InsufficientDevnetSol,
                    Refusal::InsufficientDevnetSol.message(),
                );
                return r;
            }
            Err(e) => {
                r.fail(&format!("Balance check failed: {e}"));
                return r;
            }
        }
        let (bh, last_valid) = match rpc.latest_blockhash().await {
            Ok(x) => x,
            Err(e) => {
                r.fail(&format!("Could not fetch a blockhash: {e}"));
                return r;
            }
        };
        let Some(bh_bytes) = decode_pubkey(&bh) else {
            r.fail("Blockhash was not valid base58");
            return r;
        };
        r.last_valid_block_height = Some(last_valid);
        let msg = memo_message(&self.pubkey_bytes(), &bh_bytes, memo).encode();
        r.message_digest = Some(sha256_prefixed(&msg));
        let (tx, sig) = match self.sign_message(&msg, &gate()) {
            Ok(x) => x,
            Err(refusal) => {
                r.block(refusal, refusal.message());
                return r;
            }
        };
        r.signature = Some(sig.clone());
        r.explorer_url = Some(format!(
            "https://explorer.solana.com/tx/{sig}?cluster=devnet"
        ));
        r.step("authorized", "Policy passed (Memo program only, sandbox fee payer, no transfers) and the gate was re-checked; transaction signed.");
        let b64 = base64::engine::general_purpose::STANDARD.encode(&tx);
        match rpc.send_transaction_b64(&b64).await {
            Ok(s) if s == sig => r.step(
                "submitted",
                "RPC node acknowledged the transaction. Acknowledgement is not confirmation.",
            ),
            Ok(s) => {
                r.step("submitted", &format!("RPC returned a different signature ({s}); reconciling against the signed one."));
            }
            Err(e) => {
                r.fail(&format!(
                    "Submission failed: {e}. Not resubmitted automatically."
                ));
                return r;
            }
        }
        for _ in 0..30 {
            tokio::time::sleep(Duration::from_millis(1_000)).await;
            if r.refresh(rpc).await {
                return r;
            }
        }
        if r.state == "submitted" {
            r.state = "reconciliation_required".into();
            r.step("reconciliation_required", "No confirmation observed within 30 s. The attempt is kept for reconciliation; nothing is resubmitted.");
        }
        r
    }
}

fn write_private(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    let mut f = o.open(path).map_err(|e| format!("write key: {e}"))?;
    f.write_all(bytes).map_err(|e| format!("write key: {e}"))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RehearsalStep {
    pub state: String,
    pub t_ms: u64,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RehearsalRecord {
    pub cluster: String,
    pub cluster_verified: bool,
    pub signer_pubkey: String,
    pub memo: String,
    pub state: String,
    pub refusal: Option<Refusal>,
    pub signature: Option<String>,
    pub message_digest: Option<String>,
    pub explorer_url: Option<String>,
    pub fee_lamports: u64,
    pub balance_before_lamports: Option<u64>,
    pub last_valid_block_height: Option<u64>,
    pub slot: Option<u64>,
    pub steps: Vec<RehearsalStep>,
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl RehearsalRecord {
    fn new(pubkey: String, memo: &str) -> Self {
        RehearsalRecord {
            cluster: "devnet".into(),
            cluster_verified: false,
            signer_pubkey: pubkey,
            memo: memo.to_string(),
            state: "intent_created".into(),
            refusal: None,
            signature: None,
            message_digest: None,
            explorer_url: None,
            fee_lamports: FEE_PER_SIGNATURE,
            balance_before_lamports: None,
            last_valid_block_height: None,
            slot: None,
            steps: vec![],
        }
    }

    fn step(&mut self, state: &str, detail: &str) {
        self.state = state.into();
        self.steps.push(RehearsalStep {
            state: state.into(),
            t_ms: now_ms(),
            detail: detail.into(),
        });
    }

    fn block(&mut self, refusal: Refusal, detail: &str) {
        self.refusal = Some(refusal);
        self.step("blocked", detail);
    }

    fn fail(&mut self, detail: &str) {
        self.step("failed", detail);
    }

    pub fn is_terminal(&self) -> bool {
        matches!(
            self.state.as_str(),
            "finalized" | "failed" | "blocked" | "expired"
        )
    }

    /// Poll the signature once. Returns true when a terminal state is reached.
    pub async fn refresh(&mut self, rpc: &SolanaRpc) -> bool {
        let Some(sig) = self.signature.clone() else {
            return true;
        };
        if self.is_terminal() {
            return true;
        }
        match rpc.signature_status(&sig).await {
            Ok(Some(s)) => {
                self.slot = Some(s.slot);
                if let Some(err) = s.err {
                    self.fail(&format!("Transaction landed with an error: {err}"));
                    return true;
                }
                match s.confirmation_status.as_deref() {
                    Some("finalized") => {
                        if self.state != "observed" {
                            self.step(
                                "observed",
                                &format!("Observed on chain in slot {}.", s.slot),
                            );
                        }
                        self.step("finalized", "Finalized on devnet.");
                        return true;
                    }
                    Some("confirmed") | Some("processed") if self.state != "observed" => {
                        self.step(
                            "observed",
                            &format!(
                                "Observed on chain in slot {} ({}).",
                                s.slot,
                                s.confirmation_status.unwrap_or_default()
                            ),
                        );
                    }
                    _ => {}
                }
                false
            }
            Ok(None) => {
                if let (Some(lv), Ok(h)) = (self.last_valid_block_height, rpc.block_height().await)
                {
                    if h > lv && self.state != "observed" {
                        self.step("expired", "Blockhash expired without the transaction being observed. It can no longer land.");
                        return true;
                    }
                }
                false
            }
            Err(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signer() -> DevnetSigner {
        DevnetSigner::ephemeral([7u8; 32])
    }
    const OPEN: Gate = Gate {
        live_mode: false,
        emergency: false,
        deployment_rehearsed: true,
    };

    #[test]
    fn compact_u16_roundtrip() {
        for n in [0usize, 1, 127, 128, 255, 16_383, 16_384, 65_535] {
            let mut v = vec![];
            put_compact(&mut v, n);
            let mut i = 0;
            assert_eq!(get_compact(&v, &mut i), Some(n));
            assert_eq!(i, v.len());
        }
        let mut v = vec![];
        put_compact(&mut v, 128);
        assert_eq!(v, vec![0x80, 0x01]);
    }

    #[test]
    fn memo_message_roundtrips_and_signs() {
        let s = signer();
        let msg = memo_message(
            &s.pubkey_bytes(),
            &[9u8; 32],
            "ai-trading-studio rehearsal dep_1 abc",
        )
        .encode();
        assert_eq!(Message::decode(&msg).unwrap().encode(), msg);
        let (tx, sig58) = s.sign_message(&msg, &OPEN).unwrap();
        assert_eq!(tx[0], 1);
        let sig: [u8; 64] = tx[1..65].try_into().unwrap();
        assert_eq!(bs58::encode(sig).into_string(), sig58);
        assert!(s.verify(&tx[65..], &sig));
        assert_eq!(&tx[65..], &msg[..]);
    }

    #[test]
    fn gate_refusals() {
        let s = signer();
        let msg = memo_message(&s.pubkey_bytes(), &[1u8; 32], "x").encode();
        let g = |live, em, reh| Gate {
            live_mode: live,
            emergency: em,
            deployment_rehearsed: reh,
        };
        assert_eq!(
            s.sign_message(&msg, &g(true, false, true)).unwrap_err(),
            Refusal::LiveModeRefused
        );
        assert_eq!(
            s.sign_message(&msg, &g(false, true, true)).unwrap_err(),
            Refusal::EmergencyStop
        );
        assert_eq!(
            s.sign_message(&msg, &g(false, false, false)).unwrap_err(),
            Refusal::DeploymentNotRehearsed
        );
    }

    #[test]
    fn refuses_system_transfer() {
        let s = signer();
        let other = [5u8; 32];
        let mut data = 2u32.to_le_bytes().to_vec();
        data.extend_from_slice(&1_000u64.to_le_bytes());
        let m = Message {
            header: [1, 0, 1],
            keys: vec![
                s.pubkey_bytes(),
                other,
                decode_pubkey(SYSTEM_PROGRAM).unwrap(),
            ],
            blockhash: [1; 32],
            ixs: vec![CompiledIx {
                program_idx: 2,
                accounts: vec![0, 1],
                data,
            }],
        };
        // `other` is writable → refused before the program check.
        assert_eq!(
            s.sign_message(&m.encode(), &OPEN).unwrap_err(),
            Refusal::UnexpectedWritableAccount
        );
        // Self-transfer still refused: System program is not allowed.
        let m2 = Message {
            header: [1, 0, 1],
            keys: vec![s.pubkey_bytes(), decode_pubkey(SYSTEM_PROGRAM).unwrap()],
            blockhash: [1; 32],
            ixs: vec![CompiledIx {
                program_idx: 1,
                accounts: vec![0, 0],
                data: vec![2, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0],
            }],
        };
        assert_eq!(
            s.sign_message(&m2.encode(), &OPEN).unwrap_err(),
            Refusal::ProgramNotAllowed
        );
    }

    #[test]
    fn refuses_foreign_fee_payer_and_extra_signers() {
        let s = signer();
        let mut m = memo_message(&[3u8; 32], &[1u8; 32], "x");
        assert_eq!(
            s.sign_message(&m.encode(), &OPEN).unwrap_err(),
            Refusal::FeePayerNotSigner
        );
        m.keys[0] = s.pubkey_bytes();
        m.header = [2, 0, 0];
        assert_eq!(
            s.sign_message(&m.encode(), &OPEN).unwrap_err(),
            Refusal::SignerCountNotOne
        );
    }

    #[test]
    fn refuses_bad_memo_versioned_and_garbage() {
        let s = signer();
        let long = "a".repeat(MAX_MEMO_BYTES + 1);
        for memo in ["", long.as_str(), "line\nbreak"] {
            let m = memo_message(&s.pubkey_bytes(), &[1u8; 32], memo).encode();
            assert_eq!(
                s.sign_message(&m, &OPEN).unwrap_err(),
                Refusal::MemoInvalid,
                "{memo:?}"
            );
        }
        let mut v0 = memo_message(&s.pubkey_bytes(), &[1u8; 32], "x").encode();
        v0.insert(0, 0x80);
        assert_eq!(
            s.sign_message(&v0, &OPEN).unwrap_err(),
            Refusal::VersionedMessageUnsupported
        );
        assert_eq!(
            s.sign_message(&[1, 0, 1, 5], &OPEN).unwrap_err(),
            Refusal::MalformedMessage
        );
        let mut trailing = memo_message(&s.pubkey_bytes(), &[1u8; 32], "x").encode();
        trailing.push(0);
        assert_eq!(
            s.sign_message(&trailing, &OPEN).unwrap_err(),
            Refusal::MalformedMessage
        );
    }

    #[test]
    fn key_file_roundtrip_is_private() {
        let dir = std::env::temp_dir().join(format!("studio-signer-test-{}", now_ms()));
        let p = dir.join("devnet-sandbox-key.json");
        let a = DevnetSigner::load_or_create(&p).unwrap();
        let b = DevnetSigner::load_or_create(&p).unwrap();
        assert_eq!(a.pubkey(), b.pubkey());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&p).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        assert!(!format!("{a:?}").contains('['));
        std::fs::remove_dir_all(dir).ok();
    }

    /// Real devnet node checks our wire format and Ed25519 signature
    /// (simulation only, nothing is broadcast). An unfunded key fails with
    /// AccountNotFound/InvalidAccountForFee *after* signature verification; a malformed or badly
    /// signed transaction fails earlier with a decode/signature error.
    /// Run with: cargo test -p studio-adapters -- --ignored
    #[tokio::test]
    #[ignore]
    async fn live_devnet_simulation_accepts_our_signature() {
        let rpc = SolanaRpc::new(crate::solana::DEFAULT_DEVNET_RPC).unwrap();
        let s = DevnetSigner::ephemeral([42u8; 32]);
        let (bh, _) = rpc.latest_blockhash().await.unwrap();
        let msg = memo_message(
            &s.pubkey_bytes(),
            &decode_pubkey(&bh).unwrap(),
            "studio wire-format check",
        )
        .encode();
        let (tx, _) = s.sign_message(&msg, &OPEN).unwrap();
        let good = base64::engine::general_purpose::STANDARD.encode(&tx);
        let (err, _) = rpc.simulate_b64(&good).await.unwrap();
        // Unfunded fee payer: rejected for fees, i.e. after decoding and sigverify.
        assert!(
            err == serde_json::json!("AccountNotFound")
                || err == serde_json::json!("InvalidAccountForFee"),
            "{err}"
        );
        // Flip one signature bit: the node must reject the signature.
        let mut bad = tx.clone();
        bad[10] ^= 1;
        let bad = base64::engine::general_purpose::STANDARD.encode(&bad);
        let r = rpc.simulate_b64(&bad).await;
        let rejected = match &r {
            Err(AdapterError::Rpc { message, .. }) => message.to_lowercase().contains("signature"),
            Ok((e, _)) => e.to_string().contains("Signature"),
            _ => false,
        };
        assert!(rejected, "tampered signature was not rejected: {r:?}");
    }

    #[tokio::test]
    async fn refuses_non_devnet_cluster_without_signing() {
        // Unreachable endpoint: the cluster cannot be verified → blocked, no signature.
        let rpc = SolanaRpc::new("http://127.0.0.1:9").unwrap();
        let r = signer().rehearse(&rpc, "x", || OPEN).await;
        assert_eq!(r.state, "blocked");
        assert!(r.signature.is_none());
        assert!(!r.cluster_verified);
    }
}
