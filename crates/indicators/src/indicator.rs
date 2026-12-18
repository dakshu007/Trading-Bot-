//! O(1) incremental candle indicators. Values are `None` during warm-up.

use std::collections::VecDeque;
use studio_strategy::FeatureKey;

#[derive(Clone, Debug)]
pub struct Ema {
    period: u32,
    n: u32,
    seed: f64,
    value: Option<f64>,
}

impl Ema {
    pub fn new(period: u32) -> Self {
        Ema {
            period,
            n: 0,
            seed: 0.0,
            value: None,
        }
    }
    pub fn push(&mut self, x: f64) -> Option<f64> {
        match self.value {
            Some(v) => {
                let a = 2.0 / (self.period as f64 + 1.0);
                self.value = Some(v + a * (x - v));
            }
            None => {
                self.n += 1;
                self.seed += x;
                if self.n == self.period {
                    self.value = Some(self.seed / self.period as f64);
                }
            }
        }
        self.value
    }
}

#[derive(Clone, Debug)]
pub enum IndState {
    Sma {
        period: u32,
        buf: VecDeque<f64>,
        sum: f64,
    },
    Ema(Ema),
    Rsi {
        period: u32,
        prev: Option<f64>,
        n: u32,
        gain: f64,
        loss: f64,
        ready: bool,
    },
    Atr {
        period: u32,
        prev: Option<f64>,
        n: u32,
        acc: f64,
        value: Option<f64>,
    },
    Macd {
        fast: Ema,
        slow: Ema,
    },
    MacdSignal {
        fast: Ema,
        slow: Ema,
        signal: Ema,
    },
    Bollinger {
        period: u32,
        k: f64,
        upper: bool,
        buf: VecDeque<f64>,
        sum: f64,
        sumsq: f64,
    },
}

impl IndState {
    pub fn new(k: &FeatureKey) -> Self {
        match *k {
            FeatureKey::Sma { period, .. } => IndState::Sma {
                period,
                buf: VecDeque::new(),
                sum: 0.0,
            },
            FeatureKey::Ema { period, .. } => IndState::Ema(Ema::new(period)),
            FeatureKey::Rsi { period, .. } => IndState::Rsi {
                period,
                prev: None,
                n: 0,
                gain: 0.0,
                loss: 0.0,
                ready: false,
            },
            FeatureKey::Atr { period, .. } => IndState::Atr {
                period,
                prev: None,
                n: 0,
                acc: 0.0,
                value: None,
            },
            FeatureKey::Macd { fast, slow, .. } => IndState::Macd {
                fast: Ema::new(fast),
                slow: Ema::new(slow),
            },
            FeatureKey::MacdSignal {
                fast, slow, signal, ..
            } => IndState::MacdSignal {
                fast: Ema::new(fast),
                slow: Ema::new(slow),
                signal: Ema::new(signal),
            },
            FeatureKey::BollingerUpper {
                period,
                std_dev_x100,
                ..
            } => IndState::Bollinger {
                period,
                k: std_dev_x100 as f64 / 100.0,
                upper: true,
                buf: VecDeque::new(),
                sum: 0.0,
                sumsq: 0.0,
            },
            FeatureKey::BollingerLower {
                period,
                std_dev_x100,
                ..
            } => IndState::Bollinger {
                period,
                k: std_dev_x100 as f64 / 100.0,
                upper: false,
                buf: VecDeque::new(),
                sum: 0.0,
                sumsq: 0.0,
            },
            _ => panic!("not a candle indicator: {k:?}"),
        }
    }

    /// Feed one closed candle; returns the indicator value after the close.
    pub fn on_close(&mut self, high: f64, low: f64, close: f64) -> Option<f64> {
        match self {
            IndState::Sma { period, buf, sum } => {
                buf.push_back(close);
                *sum += close;
                if buf.len() > *period as usize {
                    *sum -= buf.pop_front().unwrap();
                }
                (buf.len() == *period as usize).then(|| *sum / *period as f64)
            }
            IndState::Ema(e) => e.push(close),
            IndState::Rsi {
                period,
                prev,
                n,
                gain,
                loss,
                ready,
            } => {
                let Some(p) = *prev else {
                    *prev = Some(close);
                    return None;
                };
                *prev = Some(close);
                let ch = close - p;
                let (g, l) = if ch > 0.0 { (ch, 0.0) } else { (0.0, -ch) };
                let per = *period as f64;
                if !*ready {
                    *gain += g;
                    *loss += l;
                    *n += 1;
                    if *n == *period {
                        *gain /= per;
                        *loss /= per;
                        *ready = true;
                    } else {
                        return None;
                    }
                } else {
                    *gain = (*gain * (per - 1.0) + g) / per;
                    *loss = (*loss * (per - 1.0) + l) / per;
                }
                Some(if *loss == 0.0 {
                    if *gain == 0.0 {
                        50.0
                    } else {
                        100.0
                    }
                } else {
                    100.0 - 100.0 / (1.0 + *gain / *loss)
                })
            }
            IndState::Atr {
                period,
                prev,
                n,
                acc,
                value,
            } => {
                let Some(pc) = *prev else {
                    *prev = Some(close);
                    return None;
                };
                *prev = Some(close);
                let tr = (high - low).max((high - pc).abs()).max((low - pc).abs());
                let per = *period as f64;
                match value {
                    Some(v) => *v = (*v * (per - 1.0) + tr) / per,
                    None => {
                        *acc += tr;
                        *n += 1;
                        if *n == *period {
                            *value = Some(*acc / per);
                        }
                    }
                }
                *value
            }
            IndState::Macd { fast, slow } => {
                let f = fast.push(close);
                let s = slow.push(close);
                match (f, s) {
                    (Some(f), Some(s)) => Some(f - s),
                    _ => None,
                }
            }
            IndState::MacdSignal { fast, slow, signal } => {
                let f = fast.push(close);
                let s = slow.push(close);
                match (f, s) {
                    (Some(f), Some(s)) => signal.push(f - s),
                    _ => None,
                }
            }
            IndState::Bollinger {
                period,
                k,
                upper,
                buf,
                sum,
                sumsq,
            } => {
                buf.push_back(close);
                *sum += close;
                *sumsq += close * close;
                if buf.len() > *period as usize {
                    let x = buf.pop_front().unwrap();
                    *sum -= x;
                    *sumsq -= x * x;
                }
                if buf.len() < *period as usize {
                    return None;
                }
                let n = *period as f64;
                let mean = *sum / n;
                let var = (*sumsq / n - mean * mean).max(0.0);
                let sd = var.sqrt();
                Some(if *upper {
                    mean + *k * sd
                } else {
                    mean - *k * sd
                })
            }
        }
    }
}
