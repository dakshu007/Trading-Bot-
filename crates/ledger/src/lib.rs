//! Append-only, balanced double-entry ledger with a hash chain. Every entry
//! must balance per asset; spendable cash and reservations can never go
//! negative. Corrections are new entries, never rewrites.

use serde::Serialize;
use std::collections::BTreeMap;
use studio_domain::atomic::signed_str;
use studio_domain::{canonical_json, sha256_prefixed};

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Posting {
    pub account: String,
    pub asset: String,
    #[serde(with = "signed_str")]
    pub amount: i128,
}

pub fn post(account: &str, asset: &str, amount: i128) -> Posting {
    Posting {
        account: account.into(),
        asset: asset.into(),
        amount,
    }
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub seq: u64,
    pub t_ms: u64,
    pub kind: String,
    pub reference: String,
    pub postings: Vec<Posting>,
    pub hash: String,
}

#[derive(Debug, PartialEq)]
pub enum LedgerError {
    Unbalanced(String),
    NegativeBalance(String, String, i128),
    Empty,
}

/// Accounts that may never go negative.
const NON_NEGATIVE: [&str; 3] = ["cash", "reserved", "positions"];

#[derive(Clone, Debug, Default)]
pub struct Ledger {
    entries: Vec<Entry>,
    balances: BTreeMap<(String, String), i128>,
    chain: String,
}

impl Ledger {
    pub fn new() -> Self {
        Ledger {
            entries: vec![],
            balances: BTreeMap::new(),
            chain: "sha256:genesis".into(),
        }
    }

    pub fn post(
        &mut self,
        t_ms: u64,
        kind: &str,
        reference: &str,
        postings: Vec<Posting>,
    ) -> Result<&Entry, LedgerError> {
        let postings: Vec<Posting> = postings.into_iter().filter(|p| p.amount != 0).collect();
        if postings.is_empty() {
            return Err(LedgerError::Empty);
        }
        let mut sums: BTreeMap<&str, i128> = BTreeMap::new();
        for p in &postings {
            *sums.entry(p.asset.as_str()).or_insert(0) += p.amount;
        }
        if let Some((asset, _)) = sums.iter().find(|(_, s)| **s != 0) {
            return Err(LedgerError::Unbalanced(asset.to_string()));
        }
        for p in &postings {
            if NON_NEGATIVE.contains(&p.account.as_str()) {
                let cur = self
                    .balances
                    .get(&(p.account.clone(), p.asset.clone()))
                    .copied()
                    .unwrap_or(0);
                if cur + p.amount < 0 {
                    return Err(LedgerError::NegativeBalance(
                        p.account.clone(),
                        p.asset.clone(),
                        cur + p.amount,
                    ));
                }
            }
        }
        for p in &postings {
            *self
                .balances
                .entry((p.account.clone(), p.asset.clone()))
                .or_insert(0) += p.amount;
        }
        let seq = self.entries.len() as u64;
        #[derive(Serialize)]
        struct Body<'a> {
            prev: &'a str,
            seq: u64,
            t: u64,
            kind: &'a str,
            reference: &'a str,
            postings: &'a [Posting],
        }
        let hash = sha256_prefixed(
            canonical_json(&Body {
                prev: &self.chain,
                seq,
                t: t_ms,
                kind,
                reference,
                postings: &postings,
            })
            .as_bytes(),
        );
        self.chain = hash.clone();
        self.entries.push(Entry {
            seq,
            t_ms,
            kind: kind.into(),
            reference: reference.into(),
            postings,
            hash,
        });
        Ok(self.entries.last().unwrap())
    }

    pub fn balance(&self, account: &str, asset: &str) -> i128 {
        self.balances
            .get(&(account.to_string(), asset.to_string()))
            .copied()
            .unwrap_or(0)
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn head_hash(&self) -> &str {
        &self.chain
    }

    /// Sum of every account per asset; must always be zero.
    pub fn trial_balance(&self) -> BTreeMap<String, i128> {
        let mut out = BTreeMap::new();
        for ((_, asset), v) in &self.balances {
            *out.entry(asset.clone()).or_insert(0) += v;
        }
        out
    }

    pub fn balances(&self) -> Vec<(String, String, i128)> {
        self.balances
            .iter()
            .filter(|(_, v)| **v != 0)
            .map(|((a, s), v)| (a.clone(), s.clone(), *v))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balanced_entries_and_invariants() {
        let mut l = Ledger::new();
        l.post(
            0,
            "deposit",
            "d1",
            vec![post("external", "SOL", -100), post("cash", "SOL", 100)],
        )
        .unwrap();
        assert_eq!(
            l.post(1, "bad", "x", vec![post("cash", "SOL", -10)]),
            Err(LedgerError::Unbalanced("SOL".into()))
        );
        assert!(matches!(
            l.post(
                1,
                "overspend",
                "x",
                vec![post("cash", "SOL", -101), post("reserved", "SOL", 101)]
            ),
            Err(LedgerError::NegativeBalance(..))
        ));
        l.post(
            2,
            "reserve",
            "r1",
            vec![post("cash", "SOL", -40), post("reserved", "SOL", 40)],
        )
        .unwrap();
        assert_eq!(l.balance("cash", "SOL"), 60);
        assert_eq!(l.balance("reserved", "SOL"), 40);
        assert!(l.trial_balance().values().all(|v| *v == 0));
        assert_eq!(l.entries().len(), 2);
    }

    #[test]
    fn hash_chain_is_deterministic() {
        let build = || {
            let mut l = Ledger::new();
            l.post(
                0,
                "deposit",
                "d1",
                vec![post("external", "SOL", -5), post("cash", "SOL", 5)],
            )
            .unwrap();
            l.post(
                1,
                "reserve",
                "r1",
                vec![post("cash", "SOL", -1), post("reserved", "SOL", 1)],
            )
            .unwrap();
            l.head_hash().to_string()
        };
        assert_eq!(build(), build());
        assert_ne!(build(), "sha256:genesis");
    }
}
