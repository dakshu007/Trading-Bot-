//! Wire-format strategy document (schema version 1). Unknown fields are
//! rejected. Quote atomic amounts are decimal strings.

use serde::{Deserialize, Serialize};
use studio_domain::atomic::as_str;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StrategyDoc {
    pub schema_version: u32,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub universe: Universe,
    #[serde(default)]
    pub trigger: Trigger,
    pub entry: ExprDoc,
    pub sizing: Sizing,
    pub exits: Exits,
    pub limits: Limits,
    pub cost_profile_id: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Universe {
    pub venues: Vec<String>,
    pub quote_assets: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_instrument_age_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_instrument_age_ms: Option<u64>,
    /// Optional allowlist of instrument ids; empty = every instrument on the venues.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub instruments: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Trigger {
    pub kind: String,
    pub event_kinds: Vec<String>,
}

impl Default for Trigger {
    fn default() -> Self {
        Trigger {
            kind: "market_event".into(),
            event_kinds: vec!["swap".into()],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Sizing {
    /// Spend a fixed quote amount per entry.
    FixedQuote {
        #[serde(with = "as_str", rename = "amountAtomic")]
        amount_atomic: u128,
    },
    /// Spend a share of available virtual budget, capped.
    BudgetBps {
        bps: u32,
        #[serde(with = "as_str", rename = "maxAtomic")]
        max_atomic: u128,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Exits {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_loss_bps: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub take_profit_bps: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trailing_stop_bps: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_hold_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_when: Option<ExprDoc>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Limits {
    pub max_open_positions: u32,
    #[serde(with = "as_str")]
    pub max_order_quote_atomic: u128,
    pub max_slippage_bps: u32,
    pub max_data_age_ms: u64,
    pub cooldown_ms: u64,
}

/// Expression node as written. Validated into a typed plan by the compiler.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExprDoc {
    pub op: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<ExprDoc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child: Option<Box<ExprDoc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<OperandDoc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right: Option<OperandDoc>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OperandDoc {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interval_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fast: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slow: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub std_dev_x100: Option<u32>,
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub ty: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<serde_json::Value>,
}

impl OperandDoc {
    pub fn feature(name: &str) -> Self {
        OperandDoc {
            feature: Some(name.into()),
            ..Default::default()
        }
    }
    pub fn windowed(name: &str, window_ms: u64) -> Self {
        OperandDoc {
            feature: Some(name.into()),
            window_ms: Some(window_ms),
            ..Default::default()
        }
    }
    pub fn indicator(name: &str, interval_ms: u64, period: u32) -> Self {
        OperandDoc {
            feature: Some(name.into()),
            interval_ms: Some(interval_ms),
            period: Some(period),
            ..Default::default()
        }
    }
    pub fn lit(ty: &str, value: serde_json::Value) -> Self {
        OperandDoc {
            ty: Some(ty.into()),
            value: Some(value),
            ..Default::default()
        }
    }
}

impl ExprDoc {
    pub fn group(op: &str, children: Vec<ExprDoc>) -> Self {
        ExprDoc {
            op: op.into(),
            children: Some(children),
            child: None,
            left: None,
            right: None,
        }
    }
    pub fn cmp(op: &str, left: OperandDoc, right: OperandDoc) -> Self {
        ExprDoc {
            op: op.into(),
            children: None,
            child: None,
            left: Some(left),
            right: Some(right),
        }
    }
}
