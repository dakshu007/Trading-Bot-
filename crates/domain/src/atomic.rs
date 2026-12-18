//! Integer atomic quantities and string (de)serialization helpers.

pub type Atomic = u128;

/// Serialize `u128` as a decimal string; accept string or integer on input.
pub mod as_str {
    use serde::{de, Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &u128, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&v.to_string())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u128, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            S(String),
            N(u64),
        }
        match Raw::deserialize(d)? {
            Raw::S(s) => s.trim().parse::<u128>().map_err(|_| {
                de::Error::custom(format!("expected a non-negative integer string, got {s:?}"))
            }),
            Raw::N(n) => Ok(n as u128),
        }
    }
}

/// Serialize `i128` as a decimal string.
pub mod signed_str {
    use serde::{de, Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &i128, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&v.to_string())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<i128, D::Error> {
        let s = String::deserialize(d)?;
        s.trim()
            .parse::<i128>()
            .map_err(|_| de::Error::custom("expected an integer string"))
    }
}

pub mod opt_str {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &Option<u128>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(v) => s.serialize_some(&v.to_string()),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u128>, D::Error> {
        let o: Option<String> = Option::deserialize(d)?;
        match o {
            None => Ok(None),
            Some(s) => s
                .trim()
                .parse::<u128>()
                .map(Some)
                .map_err(serde::de::Error::custom),
        }
    }
}

/// Format atomic units with `decimals` places, trimming trailing zeros.
pub fn format_atomic(v: u128, decimals: u32) -> String {
    let base = 10u128.pow(decimals);
    let whole = v / base;
    let frac = v % base;
    if frac == 0 {
        return whole.to_string();
    }
    let mut f = format!("{:0width$}", frac, width = decimals as usize);
    while f.ends_with('0') {
        f.pop();
    }
    format!("{whole}.{f}")
}

pub fn format_signed_atomic(v: i128, decimals: u32) -> String {
    if v < 0 {
        format!("-{}", format_atomic(v.unsigned_abs(), decimals))
    } else {
        format_atomic(v as u128, decimals)
    }
}

/// Parse a non-negative decimal string ("1.25") into atomic units, exactly.
pub fn parse_decimal_to_atomic(s: &str, decimals: u32) -> Option<u128> {
    let s = s.trim();
    if s.is_empty() || s.starts_with('-') {
        return None;
    }
    let (w, f) = match s.split_once('.') {
        Some((w, f)) => (w, f),
        None => (s, ""),
    };
    if f.len() > decimals as usize
        || (!w.chars().all(|c| c.is_ascii_digit()))
        || !f.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let whole: u128 = if w.is_empty() { 0 } else { w.parse().ok()? };
    let mut frac_s = f.to_string();
    while frac_s.len() < decimals as usize {
        frac_s.push('0');
    }
    let frac: u128 = if frac_s.is_empty() {
        0
    } else {
        frac_s.parse().ok()?
    };
    whole.checked_mul(10u128.pow(decimals))?.checked_add(frac)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_and_parse_round_trip() {
        assert_eq!(format_atomic(1_500_000_000, 9), "1.5");
        assert_eq!(format_atomic(1_000_000_000, 9), "1");
        assert_eq!(format_atomic(1, 9), "0.000000001");
        assert_eq!(parse_decimal_to_atomic("1.5", 9), Some(1_500_000_000));
        assert_eq!(parse_decimal_to_atomic("0.000000001", 9), Some(1));
        assert_eq!(parse_decimal_to_atomic("0.0000000001", 9), None);
        assert_eq!(parse_decimal_to_atomic("-1", 9), None);
        assert_eq!(format_signed_atomic(-2_000_000_000, 9), "-2");
    }
}
