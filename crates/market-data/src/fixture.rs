//! Deterministic synthetic market generator. Produces constant-product pool
//! swaps, liquidity changes, launches, failures (rugs/abandonment) and an
//! injected feed gap. Output is a pure function of the configuration.

use crate::{venue_registry, Dataset, DatasetManifest, MissingInterval};
use sha2::{Digest, Sha256};
use studio_domain::rng::RNG_VERSION;
use studio_domain::*;

pub const GENERATOR_VERSION: &str = "synthetic-cp-v1";

#[derive(Clone, Debug)]
pub struct FixtureConfig {
    pub seed: u64,
    pub start_ms: u64,
    pub duration_ms: u64,
    pub instruments: usize,
    /// Multiplies every swap arrival rate (load testing).
    pub activity_scale: f64,
}

impl Default for FixtureConfig {
    fn default() -> Self {
        FixtureConfig {
            seed: 20_260_101,
            start_ms: 1_767_225_600_000,
            duration_ms: 3 * 3_600_000,
            instruments: 18,
            activity_scale: 1.0,
        }
    }
}

const NAMES: [(&str, &str); 24] = [
    ("VLRA", "Velora"),
    ("QFIN", "Quillfin"),
    ("BMOS", "Brightmoss"),
    ("TNDX", "Tundrix"),
    ("CPLF", "Copperleaf"),
    ("NMBK", "Nimbusk"),
    ("ORCH", "Orchidra"),
    ("SLTW", "Saltwhistle"),
    ("EMBR", "Emberly"),
    ("GLSW", "Glasswing"),
    ("DRFT", "Driftmark"),
    ("LMHK", "Lumenhook"),
    ("PBQZ", "Pebblequartz"),
    ("HLWF", "Hollowfern"),
    ("CNDM", "Cindermoth"),
    ("STRG", "Starling Ridge"),
    ("MRWL", "Marrowlight"),
    ("FNCH", "Finchgate"),
    ("OKVL", "Oakvale"),
    ("RVTN", "Rivetine"),
    ("SNDR", "Sundrop"),
    ("WSPR", "Whisperkelp"),
    ("ZEPH", "Zephyrine"),
    ("KLNT", "Kilnstone"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Personality {
    Steady,
    PumpDump,
    Grind,
    Fade,
    Rug,
    Choppy,
    Dead,
}

struct Regime {
    until_ms: u64,
    rate_per_s: f64,
    buy_p: f64,
    size_sol: f64,
}

fn regimes(p: Personality, rng: &mut Xoshiro256, from: u64, to: u64) -> Vec<Regime> {
    let mut out = Vec::new();
    let mut t = from;
    let push =
        |dur_min: f64, rate: f64, buy: f64, size: f64, t: &mut u64, out: &mut Vec<Regime>| {
            *t += (dur_min * 60_000.0) as u64;
            out.push(Regime {
                until_ms: *t,
                rate_per_s: rate,
                buy_p: buy,
                size_sol: size,
            });
        };
    while t < to {
        let r = rng.next_f64();
        match p {
            Personality::Steady => push(
                10.0 + 20.0 * r,
                0.15 + 0.25 * rng.next_f64(),
                0.49 + 0.03 * rng.next_f64(),
                0.6,
                &mut t,
                &mut out,
            ),
            Personality::Grind => push(
                8.0 + 15.0 * r,
                0.2 + 0.3 * rng.next_f64(),
                0.53 + 0.02 * rng.next_f64(),
                0.5,
                &mut t,
                &mut out,
            ),
            Personality::Choppy => {
                let up = rng.chance(0.5);
                push(
                    3.0 + 6.0 * r,
                    0.4 + 0.6 * rng.next_f64(),
                    if up { 0.6 } else { 0.4 },
                    0.7,
                    &mut t,
                    &mut out,
                )
            }
            Personality::Fade => push(
                10.0 + 15.0 * r,
                0.1 + 0.2 * rng.next_f64(),
                0.46,
                0.4,
                &mut t,
                &mut out,
            ),
            Personality::Dead => push(30.0, 0.01 + 0.02 * r, 0.48, 0.2, &mut t, &mut out),
            Personality::PumpDump => {
                push(6.0 + 10.0 * r, 0.08, 0.5, 0.3, &mut t, &mut out);
                push(
                    4.0 + 6.0 * rng.next_f64(),
                    1.2 + 1.5 * rng.next_f64(),
                    0.66,
                    0.9,
                    &mut t,
                    &mut out,
                );
                push(2.0 + 3.0 * rng.next_f64(), 1.5, 0.5, 1.0, &mut t, &mut out);
                push(5.0 + 6.0 * rng.next_f64(), 1.0, 0.32, 0.9, &mut t, &mut out);
                push(25.0, 0.05, 0.47, 0.2, &mut t, &mut out);
            }
            Personality::Rug => {
                push(8.0 + 10.0 * r, 0.3, 0.55, 0.5, &mut t, &mut out);
                push(6.0 + 6.0 * rng.next_f64(), 0.9, 0.6, 0.7, &mut t, &mut out);
                // marker regime: rug happens at the start of this regime
                push(60.0, 0.02, 0.2, 0.2, &mut t, &mut out);
            }
        }
    }
    out
}

fn mint_like(rng: &mut Xoshiro256) -> String {
    const ALPHA: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
    let mut s = String::from("FX");
    for _ in 0..38 {
        s.push(ALPHA[(rng.next_u64() % ALPHA.len() as u64) as usize] as char);
    }
    s
}

struct Raw {
    source_ms: u64,
    inst: u32,
    venue: u16,
    ordinal: u32,
    payload: EventPayload,
}

pub fn generate(cfg: &FixtureConfig) -> Dataset {
    let venues = venue_registry();
    let mut rng = Xoshiro256::seed(cfg.seed);
    let start = cfg.start_ms;
    let end = cfg.start_ms + cfg.duration_ms;
    let personalities = [
        Personality::PumpDump,
        Personality::Steady,
        Personality::Grind,
        Personality::Choppy,
        Personality::Rug,
        Personality::Fade,
        Personality::PumpDump,
        Personality::Dead,
        Personality::Grind,
        Personality::Choppy,
        Personality::Steady,
        Personality::PumpDump,
        Personality::Fade,
        Personality::Rug,
        Personality::Choppy,
        Personality::Grind,
        Personality::PumpDump,
        Personality::Steady,
    ];
    let mut instruments = Vec::new();
    let mut raws: Vec<Raw> = Vec::new();
    let gap_venue: u16 = 1;
    let gap_start = start + 95 * 60_000;
    let gap_end = gap_start + 25_000;

    for i in 0..cfg.instruments {
        let p = personalities[i % personalities.len()];
        let venue: u16 = match i % 3 {
            0 => 0,
            1 => 1,
            _ => 2,
        };
        let fee_bps = venues[venue as usize].fee_bps as u128;
        let launched_in_window = rng.chance(0.4) && venue == 0;
        let created_ms = if launched_in_window {
            start + rng.range_u64(5, 100) * 60_000
        } else {
            start - rng.range_u64(20, 600) * 60_000
        };
        let (name_sym, name) = NAMES[i % NAMES.len()];
        let id = mint_like(&mut rng);
        let pool_id = mint_like(&mut rng);
        let base_decimals = 6u32;
        let quote_sol = match venue {
            0 => 30.0 + 90.0 * rng.next_f64(),
            1 => 80.0 + 500.0 * rng.next_f64(),
            _ => 150.0 + 1500.0 * rng.next_f64(),
        };
        let price = 10f64.powf(-6.0 + 3.0 * rng.next_f64());
        let mut q: u128 = (quote_sol * ONE_QUOTE as f64) as u128;
        let mut b: u128 = ((quote_sol / price) * 1e6) as u128;
        instruments.push(InstrumentMeta {
            id,
            pool_id,
            symbol: name_sym.to_string(),
            name: name.to_string(),
            venue,
            base_decimals,
            quote_asset: QUOTE_ASSET.into(),
            created_ms,
            safety: "unknown".into(),
        });
        let inst = i as u32;
        let first = created_ms.max(start);
        let mut ordinal = 0u32;
        raws.push(Raw {
            source_ms: first,
            inst,
            venue,
            ordinal,
            payload: EventPayload::InstrumentDiscovered {
                base_reserve: b,
                quote_reserve: q,
            },
        });
        ordinal += 1;
        let traders = rng.range_u64(25, 320);
        let trader_base = rng.next_u64();
        let regs = regimes(p, &mut rng, first, end);
        let mut t = first as f64;
        let mut reg_i = 0usize;
        let mut rugged = false;
        while (t as u64) < end {
            while reg_i < regs.len() - 1 && t as u64 >= regs[reg_i].until_ms {
                reg_i += 1;
            }
            let reg = &regs[reg_i];
            if p == Personality::Rug
                && !rugged
                && reg_i + 1 == regs.len()
                && t as u64 >= regs[reg_i.saturating_sub(1)].until_ms
            {
                // pull 96% of liquidity
                rugged = true;
                q = q * 4 / 100;
                b = b * 4 / 100;
                raws.push(Raw {
                    source_ms: t as u64,
                    inst,
                    venue,
                    ordinal,
                    payload: EventPayload::LiquidityChange {
                        base_reserve_after: b,
                        quote_reserve_after: q,
                        added: false,
                    },
                });
                ordinal += 1;
            }
            let rate = (reg.rate_per_s * cfg.activity_scale).max(0.001);
            t += rng.exp(1000.0 / rate).max(1.0);
            let ts = t as u64;
            if ts >= end {
                break;
            }
            if rng.chance(0.004) && !rugged {
                // liquidity add/remove of 3–15%
                let pct = rng.range_u64(3, 15) as u128;
                let added = rng.chance(0.6);
                if added {
                    q += q * pct / 100;
                    b += b * pct / 100;
                } else {
                    q -= q * pct / 100;
                    b -= b * pct / 100;
                }
                raws.push(Raw {
                    source_ms: ts,
                    inst,
                    venue,
                    ordinal,
                    payload: EventPayload::LiquidityChange {
                        base_reserve_after: b,
                        quote_reserve_after: q,
                        added,
                    },
                });
                ordinal += 1;
                continue;
            }
            let side = if rng.chance(reg.buy_p) {
                Side::Buy
            } else {
                Side::Sell
            };
            let size = (reg.size_sol * (0.6 * rng.normal()).exp()).clamp(0.01, 25.0);
            let mut quote_amt = (size * ONE_QUOTE as f64) as u128;
            let trader = trader_base.wrapping_add(rng.range_u64(0, traders));
            let base_amt;
            match side {
                Side::Buy => {
                    let net = quote_amt * (10_000 - fee_bps) / 10_000;
                    base_amt = b * net / (q + net);
                    if base_amt == 0 || base_amt >= b {
                        continue;
                    }
                    q += quote_amt;
                    b -= base_amt;
                }
                Side::Sell => {
                    if quote_amt * 4 >= q {
                        quote_amt = q / 5;
                    }
                    // base needed to receive quote_amt, fee applied on input
                    let gross_base = b * quote_amt / (q - quote_amt);
                    base_amt = gross_base * 10_000 / (10_000 - fee_bps);
                    let net_in = base_amt * (10_000 - fee_bps) / 10_000;
                    let out = q * net_in / (b + net_in);
                    if out == 0 {
                        continue;
                    }
                    quote_amt = out;
                    b += base_amt;
                    q -= out;
                }
            }
            if q < ONE_QUOTE / 10 || b == 0 {
                break;
            }
            raws.push(Raw {
                source_ms: ts,
                inst,
                venue,
                ordinal,
                payload: EventPayload::Swap {
                    side,
                    trader,
                    base_amount: base_amt,
                    quote_amount: quote_amt,
                    base_reserve_after: b,
                    quote_reserve_after: q,
                },
            });
            ordinal += 1;
        }
    }

    // Injected outage on one venue: events in the gap are lost (not backfilled).
    raws.retain(|r| !(r.venue == gap_venue && r.source_ms >= gap_start && r.source_ms < gap_end));
    raws.push(Raw {
        source_ms: gap_start,
        inst: NO_INSTRUMENT,
        venue: gap_venue,
        ordinal: 0,
        payload: EventPayload::FeedHealth {
            status: FeedStatus::Gap,
            detail: "Synthetic outage: stream disconnected; events in this interval are missing"
                .into(),
        },
    });
    raws.push(Raw {
        source_ms: gap_end,
        inst: NO_INSTRUMENT,
        venue: gap_venue,
        ordinal: 1,
        payload: EventPayload::FeedHealth {
            status: FeedStatus::Healthy,
            detail: "Stream reconnected; gap not backfilled".into(),
        },
    });

    // Receipt times: source + feed delay, monotonic per instrument.
    raws.sort_by_key(|r| (r.source_ms, r.inst, r.ordinal));
    let mut last_receipt = vec![0u64; cfg.instruments + 1];
    let mut delay_rng = Xoshiro256::seed(cfg.seed ^ 0xD1E5);
    let mut timed: Vec<(u64, Raw)> = raws
        .into_iter()
        .map(|r| {
            let slot = if r.inst == NO_INSTRUMENT {
                cfg.instruments
            } else {
                r.inst as usize
            };
            let rec = (r.source_ms + delay_rng.range_u64(40, 250)).max(last_receipt[slot] + 1);
            last_receipt[slot] = rec;
            (rec, r)
        })
        .collect();
    timed.sort_by_key(|(rec, r)| (*rec, r.inst, r.ordinal));

    let mut hasher = Sha256::new();
    let events: Vec<MarketEvent> = timed
        .into_iter()
        .enumerate()
        .map(|(seq, (rec, r))| {
            let sig_src = format!("{}:{}:{}:{}", cfg.seed, r.inst, r.venue, r.ordinal);
            let signature = format!("synth{}", &sha256_hex(sig_src.as_bytes())[..40]);
            let ev = MarketEvent {
                schema_version: EVENT_SCHEMA_VERSION,
                seq: seq as u64,
                source_id: 0,
                venue: r.venue,
                inst: r.inst,
                source_time_ms: Some(r.source_ms),
                receipt_time_ms: rec,
                slot: 300_000_000 + (r.source_ms - start) / 400,
                signature,
                ix_index: 0,
                commitment: Commitment::Confirmed,
                ordering: OrderingQuality::Total,
                payload: r.payload,
            };
            hasher.update(canonical_json(&ev).as_bytes());
            hasher.update(b"\n");
            ev
        })
        .collect();
    let hash = format!("sha256:{}", hex::encode(hasher.finalize()));

    let manifest = DatasetManifest {
        id: "fixture-solana-synthetic".into(),
        version: format!("{GENERATOR_VERSION}-seed{}", cfg.seed),
        hash,
        seed: cfg.seed,
        generator_version: GENERATOR_VERSION.into(),
        rng_version: RNG_VERSION.into(),
        synthetic: true,
        label: "Synthetic demo data".into(),
        source: "Deterministic local generator (no external provider)".into(),
        interval_start_ms: start,
        interval_end_ms: end,
        event_schema_version: EVENT_SCHEMA_VERSION,
        event_count: events.len(),
        instrument_count: instruments.len(),
        ordering_quality: "total (synthetic, receipt-time order)".into(),
        missing_intervals: vec![MissingInterval { venue: venues[gap_venue as usize].id.clone(), start_ms: gap_start, end_ms: gap_end, reason: "Injected synthetic outage; events were dropped and not backfilled".into() }],
        universe_rule: "All generated instruments, including abandoned and rugged pools (no survivorship filter)".into(),
        includes_failed_instruments: true,
        license: "Synthetic data generated locally; no third-party rights".into(),
        notes: vec![
            "Prices, liquidity and trades are synthetic and do not represent any real token or venue.".into(),
            "Fixture venues approximate pool mechanics as constant product; they are not supported real venues.".into(),
            "Receipt delay of 40–250 ms is simulated; block times are synthetic.".into(),
        ],
    };
    Dataset {
        manifest,
        venues,
        instruments,
        events,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generation_is_deterministic_and_ordered() {
        let cfg = FixtureConfig {
            duration_ms: 30 * 60_000,
            ..Default::default()
        };
        let a = generate(&cfg);
        let b = generate(&cfg);
        assert_eq!(a.manifest.hash, b.manifest.hash);
        assert!(a.events.len() > 1000, "events: {}", a.events.len());
        for w in a.events.windows(2) {
            assert!(w[0].receipt_time_ms <= w[1].receipt_time_ms);
            assert!(w[0].seq < w[1].seq);
        }
        let c = generate(&FixtureConfig { seed: 7, ..cfg });
        assert_ne!(a.manifest.hash, c.manifest.hash);
    }

    #[test]
    fn swaps_preserve_positive_reserves_and_gap_is_empty() {
        let ds = generate(&FixtureConfig::default());
        let gap = &ds.manifest.missing_intervals[0];
        let gap_venue = ds.venue_index(&gap.venue).unwrap();
        for e in &ds.events {
            if let EventPayload::Swap {
                base_reserve_after,
                quote_reserve_after,
                ..
            } = e.payload
            {
                assert!(base_reserve_after > 0 && quote_reserve_after > 0);
                let st = e.source_time_ms.unwrap();
                assert!(!(e.venue == gap_venue && st >= gap.start_ms && st < gap.end_ms));
            }
        }
    }
}
