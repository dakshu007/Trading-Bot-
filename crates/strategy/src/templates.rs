//! Educational templates (synthetic fixtures; not recommendations).

use crate::schema::StrategyDoc;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Template {
    pub id: &'static str,
    pub level: &'static str,
    pub summary: &'static str,
    pub doc: StrategyDoc,
}

const RAW: [(&str, &str, &str, &str); 4] = [
    (
        "active-liquid-momentum",
        "Beginner",
        "Unusual activity + liquidity + short-term momentum, with stop, target and time exits.",
        include_str!("../../../fixtures/strategies/active-liquid-momentum.json"),
    ),
    (
        "rsi-oversold-bounce",
        "Intermediate",
        "Mean reversion on oversold RSI in liquid pools, sized as a share of budget.",
        include_str!("../../../fixtures/strategies/rsi-oversold-bounce.json"),
    ),
    (
        "ema-crossover-trend",
        "Intermediate",
        "EMA(9/21) crossover trend-following with a trailing stop and a rule-based exit.",
        include_str!("../../../fixtures/strategies/ema-crossover-trend.json"),
    ),
    (
        "fixture-rule-a",
        "Test fixture",
        "Specification fixture used by engine tests.",
        include_str!("../../../fixtures/strategies/fixture-rule-a.json"),
    ),
];

pub fn templates() -> Vec<Template> {
    RAW.iter()
        .map(|(id, level, summary, json)| Template {
            id,
            level,
            summary,
            doc: serde_json::from_str(json)
                .unwrap_or_else(|e| panic!("template {id} is invalid JSON: {e}")),
        })
        .collect()
}

pub fn template(id: &str) -> Option<Template> {
    templates().into_iter().find(|t| t.id == id)
}
