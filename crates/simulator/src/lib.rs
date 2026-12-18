//! Conservative execution simulator: delayed arrival, constant-product
//! pricing at arrival time, venue/network/priority fees, slippage guard,
//! quote expiry and seeded transaction failures. Pure integer accounting.

use serde::Serialize;
use studio_domain::atomic::as_str;
use studio_domain::Xoshiro256;

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CostProfile {
    pub id: String,
    pub label: String,
    #[serde(with = "as_str")]
    pub network_fee_atomic: u128,
    #[serde(with = "as_str")]
    pub priority_fee_atomic: u128,
    pub delay_ms: u64,
    pub delay_jitter_ms: u64,
    pub failure_ppm: u32,
    pub quote_ttl_ms: u64,
    pub assumptions: Vec<String>,
}

pub fn cost_profiles() -> Vec<CostProfile> {
    let base_assumptions = |extra: &str| {
        vec![
            "Synthetic profile: fees and delays are assumptions, not measurements of any real venue or network.".to_string(),
            "Orders execute against pool reserves at simulated arrival time, not at the signal price.".to_string(),
            "Our own orders are assumed not to move the simulated pool for later market events (negligible-impact assumption).".to_string(),
            "Failed transactions still pay network and priority fees; expired quotes are never submitted.".to_string(),
            extra.to_string(),
        ]
    };
    vec![
        CostProfile {
            id: "fixture-cost-v1".into(),
            label: "Base".into(),
            network_fee_atomic: 5_000,
            priority_fee_atomic: 100_000,
            delay_ms: 600,
            delay_jitter_ms: 900,
            failure_ppm: 30_000,
            quote_ttl_ms: 4_000,
            assumptions: base_assumptions(
                "Base: 0.6–1.5 s arrival delay, 3% random transaction failure.",
            ),
        },
        CostProfile {
            id: "fixture-cost-conservative-v1".into(),
            label: "Conservative".into(),
            network_fee_atomic: 5_000,
            priority_fee_atomic: 1_000_000,
            delay_ms: 1_500,
            delay_jitter_ms: 2_500,
            failure_ppm: 80_000,
            quote_ttl_ms: 3_500,
            assumptions: base_assumptions(
                "Conservative: 1.5–4 s arrival delay, 8% failure, high priority fees.",
            ),
        },
        CostProfile {
            id: "fixture-cost-optimistic-v1".into(),
            label: "Optimistic".into(),
            network_fee_atomic: 5_000,
            priority_fee_atomic: 10_000,
            delay_ms: 250,
            delay_jitter_ms: 250,
            failure_ppm: 10_000,
            quote_ttl_ms: 5_000,
            assumptions: base_assumptions(
                "Optimistic: 0.25–0.5 s delay, 1% failure. Treat results as an upper bound.",
            ),
        },
    ]
}

pub fn cost_profile(id: &str) -> Option<CostProfile> {
    cost_profiles().into_iter().find(|p| p.id == id)
}

/// Constant-product output with the fee charged on input.
/// Returns (amount_out, fee_in_input_units).
pub fn cp_out(r_in: u128, r_out: u128, amount_in: u128, fee_bps: u32) -> (u128, u128) {
    let fee = amount_in * fee_bps as u128 / 10_000;
    let net = amount_in - fee;
    if r_in + net == 0 {
        return (0, fee);
    }
    (r_out * net / (r_in + net), fee)
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Dir {
    /// Spend quote, receive base.
    Buy,
    /// Spend base, receive quote.
    Sell,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    pub dir: Dir,
    #[serde(with = "as_str")]
    pub amount_in: u128,
    #[serde(with = "as_str")]
    pub expected_out: u128,
    #[serde(with = "as_str")]
    pub min_out: u128,
    pub impact_bps: u32,
    pub quoted_at_ms: u64,
    pub fee_bps: u32,
}

/// (r_in, r_out) for a direction given (base, quote) reserves.
fn orient(dir: Dir, base: u128, quote: u128) -> (u128, u128) {
    match dir {
        Dir::Buy => (quote, base),
        Dir::Sell => (base, quote),
    }
}

pub fn quote(
    dir: Dir,
    base: u128,
    quote: u128,
    amount_in: u128,
    fee_bps: u32,
    slippage_bps: u32,
    now: u64,
) -> Option<Quote> {
    if base == 0 || quote == 0 || amount_in == 0 {
        return None;
    }
    let (r_in, r_out) = orient(dir, base, quote);
    let (out, _) = cp_out(r_in, r_out, amount_in, fee_bps);
    if out == 0 {
        return None;
    }
    // price impact versus spot, excluding the venue fee
    let net = amount_in - amount_in * fee_bps as u128 / 10_000;
    let spot_out = r_out * net / r_in;
    let impact_bps = (spot_out.saturating_sub(out) * 10_000)
        .checked_div(spot_out)
        .map(|v| v as u32)
        .unwrap_or(10_000);
    let min_out = out * (10_000 - slippage_bps.min(9_999) as u128) / 10_000;
    Some(Quote {
        dir,
        amount_in,
        expected_out: out,
        min_out,
        impact_bps,
        quoted_at_ms: now,
        fee_bps,
    })
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum FillOutcome {
    Filled {
        #[serde(with = "as_str", rename = "amountIn")]
        amount_in: u128,
        #[serde(with = "as_str", rename = "amountOut")]
        amount_out: u128,
        #[serde(with = "as_str", rename = "venueFee")]
        venue_fee: u128,
        #[serde(with = "as_str", rename = "networkFee")]
        network_fee: u128,
    },
    Failed {
        reason: String,
        #[serde(with = "as_str", rename = "networkFee")]
        network_fee: u128,
    },
    Expired {
        reason: String,
    },
}

/// Simulated arrival delay for an order created at `now`.
pub fn arrival_time(now: u64, profile: &CostProfile, rng: &mut Xoshiro256) -> u64 {
    now + profile.delay_ms + rng.range_u64(0, profile.delay_jitter_ms)
}

/// Execute a quote against reserves observed at arrival time.
pub fn execute(
    q: &Quote,
    base: u128,
    quote_res: u128,
    arrival_ms: u64,
    profile: &CostProfile,
    rng: &mut Xoshiro256,
) -> FillOutcome {
    let network_fee = profile.network_fee_atomic + profile.priority_fee_atomic;
    if arrival_ms.saturating_sub(q.quoted_at_ms) > profile.quote_ttl_ms {
        return FillOutcome::Expired {
            reason: "quote_expired_before_submission".into(),
        };
    }
    // draw the failure lottery before inspecting the market so the random
    // stream does not depend on price paths
    let failed = rng.next_u64() % 1_000_000 < profile.failure_ppm as u64;
    if failed {
        return FillOutcome::Failed {
            reason: "transaction_failed".into(),
            network_fee,
        };
    }
    if base == 0 || quote_res == 0 {
        return FillOutcome::Failed {
            reason: "pool_unavailable".into(),
            network_fee,
        };
    }
    let (r_in, r_out) = orient(q.dir, base, quote_res);
    let (out, fee) = cp_out(r_in, r_out, q.amount_in, q.fee_bps);
    if out < q.min_out {
        return FillOutcome::Failed {
            reason: "slippage_exceeded".into(),
            network_fee,
        };
    }
    FillOutcome::Filled {
        amount_in: q.amount_in,
        amount_out: out,
        venue_fee: fee,
        network_fee,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hand_calculated_constant_product_fill() {
        // pool: 100 SOL / 1,000,000 tokens (6 dp → 1e12 atomic); buy 1 SOL at 1% fee
        let base = 1_000_000_000_000u128;
        let quote_r = 100_000_000_000u128;
        let (out, fee) = cp_out(quote_r, base, 1_000_000_000, 100);
        assert_eq!(fee, 10_000_000);
        // out = 1e12 * 0.99e9 / (100e9 + 0.99e9) = 9_802_950_787.2… → floor
        assert_eq!(out, 9_802_950_787);
        let q = quote(Dir::Buy, base, quote_r, 1_000_000_000, 100, 300, 0).unwrap();
        assert_eq!(q.expected_out, 9_802_950_787);
        // spot out = 1e12*0.99e9/100e9 = 9_900_000_000; impact = 97_049_213*1e4/9.9e9 = 98 bps
        assert_eq!(q.impact_bps, 98);
        assert_eq!(q.min_out, 9_802_950_787 * 9_700 / 10_000);
    }

    #[test]
    fn slippage_expiry_and_fees() {
        let p = CostProfile {
            failure_ppm: 0,
            ..cost_profile("fixture-cost-v1").unwrap()
        };
        let mut rng = Xoshiro256::seed(1);
        let q = quote(
            Dir::Buy,
            1_000_000_000_000,
            100_000_000_000,
            1_000_000_000,
            100,
            100,
            0,
        )
        .unwrap();
        // price moved up 5% before arrival → fewer tokens than min_out
        match execute(&q, 950_000_000_000, 105_000_000_000, 1_000, &p, &mut rng) {
            FillOutcome::Failed {
                reason,
                network_fee,
            } => {
                assert_eq!(reason, "slippage_exceeded");
                assert_eq!(network_fee, 105_000);
            }
            o => panic!("unexpected {o:?}"),
        }
        assert!(matches!(
            execute(&q, 1_000_000_000_000, 100_000_000_000, 10_000, &p, &mut rng),
            FillOutcome::Expired { .. }
        ));
        assert!(matches!(
            execute(&q, 1_000_000_000_000, 100_000_000_000, 1_000, &p, &mut rng),
            FillOutcome::Filled { .. }
        ));
    }

    #[test]
    fn seeded_failures_are_reproducible() {
        let p = CostProfile {
            failure_ppm: 500_000,
            ..cost_profile("fixture-cost-v1").unwrap()
        };
        let q = quote(Dir::Sell, 1_000_000, 1_000_000, 1_000, 30, 500, 0).unwrap();
        let run = |seed| {
            let mut rng = Xoshiro256::seed(seed);
            (0..50)
                .map(|_| {
                    matches!(
                        execute(&q, 1_000_000, 1_000_000, 100, &p, &mut rng),
                        FillOutcome::Filled { .. }
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(run(9), run(9));
        let fills = run(9).iter().filter(|x| **x).count();
        assert!(fills > 10 && fills < 40);
    }
}
