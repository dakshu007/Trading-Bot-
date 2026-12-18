//! Tiny deterministic intent extraction used by the mock provider. It is
//! deliberately narrow: anything it does not recognize becomes a
//! clarification question, never an invented rule.

pub fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let c = c.to_ascii_lowercase();
        if c.is_alphanumeric() || c == '.' || c == '%' || c == '-' || c == '+' {
            out.push(c);
        } else {
            out.push(' ');
        }
    }
    // split "8%" into "8 %" and "-8" stays signed
    out.replace('%', " % ")
}

pub fn tokens(s: &str) -> Vec<String> {
    normalize(s)
        .split_whitespace()
        .map(|t| t.trim_end_matches('.').to_string())
        .filter(|t| !t.is_empty())
        .collect()
}

pub fn has_any(text: &str, words: &[&str]) -> bool {
    let t = format!(
        " {} ",
        normalize(text)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    );
    words
        .iter()
        .any(|w| t.contains(&format!(" {w} ")) || (w.contains(' ') && t.contains(w)))
}

pub fn num(t: &str) -> Option<f64> {
    let t = t.trim_start_matches('+');
    t.parse::<f64>().ok().filter(|x| x.is_finite())
}

/// Find the first token index matching any anchor (supports two-word anchors).
pub fn find(tokens: &[String], anchors: &[&str]) -> Option<usize> {
    for (i, _) in tokens.iter().enumerate() {
        for a in anchors {
            let parts: Vec<&str> = a.split(' ').collect();
            if i + parts.len() <= tokens.len()
                && parts
                    .iter()
                    .enumerate()
                    .all(|(k, p)| tokens[i + k].starts_with(p))
            {
                return Some(i + parts.len() - 1);
            }
        }
    }
    None
}

/// First percentage (as absolute bps) within `span` tokens after `idx`.
pub fn pct_after(tokens: &[String], idx: usize, span: usize) -> Option<u32> {
    let end = (idx + 1 + span).min(tokens.len());
    for i in idx + 1..end {
        if let Some(x) = num(&tokens[i]) {
            let is_pct = tokens
                .get(i + 1)
                .map(|t| t == "%" || t.starts_with("percent") || t == "pct")
                .unwrap_or(false);
            if is_pct {
                let bps = (x.abs() * 100.0).round();
                if bps > 0.0 && bps < 1_000_000.0 {
                    return Some(bps as u32);
                }
            }
        }
    }
    None
}

/// First number within `span` tokens after `idx`.
pub fn num_after(tokens: &[String], idx: usize, span: usize) -> Option<(f64, usize)> {
    let end = (idx + 1 + span).min(tokens.len());
    (idx + 1..end).find_map(|i| num(&tokens[i]).map(|x| (x, i)))
}

/// Number followed by a unit token (e.g. "2 sol", "30 minutes").
pub fn num_with_unit(tokens: &[String], units: &[&str]) -> Option<(f64, usize)> {
    for i in 0..tokens.len().saturating_sub(1) {
        if let Some(x) = num(&tokens[i]) {
            if units.iter().any(|u| tokens[i + 1].starts_with(u)) {
                return Some((x, i));
            }
        }
    }
    None
}

/// Duration in ms from "<n> <unit>" after an anchor.
pub fn duration_after(tokens: &[String], idx: usize, span: usize) -> Option<u64> {
    let end = (idx + 1 + span).min(tokens.len().saturating_sub(1));
    for i in idx + 1..end {
        if let Some(x) = num(&tokens[i]) {
            if let Some(ms) = unit_ms(&tokens[i + 1]) {
                return Some((x * ms as f64) as u64);
            }
        }
    }
    None
}

pub fn unit_ms(u: &str) -> Option<u64> {
    if u.starts_with("sec") || u == "s" {
        Some(1_000)
    } else if u.starts_with("min") || u == "m" {
        Some(60_000)
    } else if u.starts_with("hour") || u.starts_with("hr") || u == "h" {
        Some(3_600_000)
    } else if u.starts_with("day") || u == "d" {
        Some(86_400_000)
    } else {
        None
    }
}

pub fn looks_like_edit(msg: &str) -> bool {
    has_any(
        msg,
        &[
            "change", "set", "increase", "decrease", "raise", "lower", "remove", "drop", "delete",
            "add", "make", "tighten", "loosen", "widen", "update", "switch", "instead", "also",
            "without",
        ],
    )
}

pub fn looks_like_question(msg: &str) -> bool {
    let t = msg.trim();
    t.ends_with('?')
        && (t.to_lowercase().starts_with("what")
            || t.to_lowercase().starts_with("why")
            || t.to_lowercase().starts_with("how")
            || t.to_lowercase().starts_with("explain"))
}

/// Like [`find`], but returns the (start, end) token span and skips matches
/// whose preceding token is in `not_after` (e.g. "trailing" before "stop").
pub fn find_span(
    tokens: &[String],
    anchors: &[&str],
    not_after: &[&str],
) -> Option<(usize, usize)> {
    for i in 0..tokens.len() {
        if i > 0 && not_after.iter().any(|w| tokens[i - 1] == *w) {
            continue;
        }
        for a in anchors {
            let parts: Vec<&str> = a.split(' ').collect();
            if i + parts.len() <= tokens.len()
                && parts
                    .iter()
                    .enumerate()
                    .all(|(k, p)| tokens[i + k].starts_with(p))
            {
                return Some((i, i + parts.len() - 1));
            }
        }
    }
    None
}

/// Words that end the phrase belonging to one exit parameter.
pub const CLAUSE_BREAKS: &[&str] = &[
    "and", "but", "then", "take", "target", "trailing", "stop", "tp", "hold", "exit", "sell",
    "use", "with", "per", "each",
];

/// Percentage bound to an anchor: first a percentage that follows the anchor
/// inside the same clause, otherwise one written immediately before it
/// ("6% stop loss").
pub fn pct_near(tokens: &[String], span: (usize, usize), max_after: usize) -> Option<u32> {
    let (start, end) = span;
    let stop = (end + 1 + max_after).min(tokens.len());
    for i in end + 1..stop {
        if CLAUSE_BREAKS.contains(&tokens[i].as_str()) {
            break;
        }
        if let Some(x) = num(&tokens[i]) {
            let is_pct = tokens
                .get(i + 1)
                .map(|t| t == "%" || t.starts_with("percent") || t == "pct")
                .unwrap_or(false);
            if is_pct {
                let bps = (x.abs() * 100.0).round();
                if bps > 0.0 && bps < 1_000_000.0 {
                    return Some(bps as u32);
                }
            }
        }
    }
    if start >= 2 {
        let unit = &tokens[start - 1];
        if unit == "%" || unit.starts_with("percent") || unit == "pct" {
            if let Some(x) = num(&tokens[start - 2]) {
                let bps = (x.abs() * 100.0).round();
                if bps > 0.0 && bps < 1_000_000.0 {
                    return Some(bps as u32);
                }
            }
        }
    }
    None
}

/// First number after `idx` within `span` tokens, not crossing a clause break.
pub fn num_in_clause(tokens: &[String], idx: usize, span: usize) -> Option<(f64, usize)> {
    let end = (idx + 1 + span).min(tokens.len());
    for (i, t) in tokens.iter().enumerate().take(end).skip(idx + 1) {
        if CLAUSE_BREAKS.contains(&t.as_str()) {
            return None;
        }
        if let Some(x) = num(t) {
            return Some((x, i));
        }
    }
    None
}
