//! Three-valued rule evaluation. Missing data is `Unknown`, never `false`
//! evidence and never zero. Entries require the whole expression be `True`.
//!
//! Semantics:
//! * all: False if any child False; else Unknown if any Unknown; else True.
//! * any: True if any child True; else Unknown if any Unknown; else False.
//! * not: True↔False, Unknown stays Unknown.
//! * crossovers need valid previous and current values on both sides.
//!   crosses_above: prev_left ≤ prev_right and cur_left > cur_right.
//!   crosses_below: prev_left ≥ prev_right and cur_left < cur_right.
//!   A missing value resets the remembered previous pair.

use crate::catalog::Value;
use crate::compile::{Node, Plan, Slot};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CmpOp {
    Gt,
    Gte,
    Lt,
    Lte,
    Eq,
}

impl CmpOp {
    pub fn symbol(&self) -> &'static str {
        match self {
            CmpOp::Gt => ">",
            CmpOp::Gte => "≥",
            CmpOp::Lt => "<",
            CmpOp::Lte => "≤",
            CmpOp::Eq => "=",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tri {
    True,
    False,
    Unknown,
}

impl std::ops::Not for Tri {
    type Output = Tri;
    fn not(self) -> Tri {
        match self {
            Tri::True => Tri::False,
            Tri::False => Tri::True,
            Tri::Unknown => Tri::Unknown,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleResult {
    pub rule: u16,
    pub left: Option<Value>,
    pub right: Option<Value>,
    pub result: Tri,
}

/// Per-evaluation scratch space for crossover results (avoids allocation).
#[derive(Clone, Debug, Default)]
pub struct EvalScratch {
    pub cross: Vec<Tri>,
}

#[inline]
fn resolve(slot: &Slot, values: &[Option<Value>]) -> Option<Value> {
    match slot {
        Slot::Feature { index } => values.get(*index as usize).copied().flatten(),
        Slot::Const { value } => Some(*value),
    }
}

#[inline]
pub fn compare(op: CmpOp, a: Value, b: Value) -> bool {
    match (a, b) {
        (Value::Atomic(x), Value::Atomic(y)) => match op {
            CmpOp::Gt => x > y,
            CmpOp::Gte => x >= y,
            CmpOp::Lt => x < y,
            CmpOp::Lte => x <= y,
            CmpOp::Eq => x == y,
        },
        _ => {
            let (x, y) = (a.as_f64(), b.as_f64());
            match op {
                CmpOp::Gt => x > y,
                CmpOp::Gte => x >= y,
                CmpOp::Lt => x < y,
                CmpOp::Lte => x <= y,
                CmpOp::Eq => (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0),
            }
        }
    }
}

/// Advance crossover memory. Must run on every evaluation of an instrument,
/// before `eval_fast`/`eval_detailed`, so short-circuiting cannot skip state.
pub fn update_crossovers(
    plan: &Plan,
    values: &[Option<Value>],
    prev: &mut [Option<(f64, f64)>],
    scratch: &mut EvalScratch,
) {
    for node in &plan.nodes {
        if let Node::Cross {
            up,
            left,
            right,
            state,
            ..
        } = node
        {
            let s = *state as usize;
            if scratch.cross.len() <= s {
                scratch.cross.resize(s + 1, Tri::Unknown);
            }
            let cur = match (resolve(left, values), resolve(right, values)) {
                (Some(l), Some(r)) => Some((l.as_f64(), r.as_f64())),
                _ => None,
            };
            let result = match (prev[s], cur) {
                (Some((pl, pr)), Some((cl, cr))) => {
                    let hit = if *up {
                        pl <= pr && cl > cr
                    } else {
                        pl >= pr && cl < cr
                    };
                    if hit {
                        Tri::True
                    } else {
                        Tri::False
                    }
                }
                _ => Tri::Unknown,
            };
            scratch.cross[s] = result;
            prev[s] = cur;
        }
    }
}

fn eval_node(plan: &Plan, idx: u16, values: &[Option<Value>], scratch: &EvalScratch) -> Tri {
    match &plan.nodes[idx as usize] {
        Node::All { children } => {
            let mut unknown = false;
            for c in children {
                match eval_node(plan, *c, values, scratch) {
                    Tri::False => return Tri::False,
                    Tri::Unknown => unknown = true,
                    Tri::True => {}
                }
            }
            if unknown {
                Tri::Unknown
            } else {
                Tri::True
            }
        }
        Node::Any { children } => {
            let mut unknown = false;
            for c in children {
                match eval_node(plan, *c, values, scratch) {
                    Tri::True => return Tri::True,
                    Tri::Unknown => unknown = true,
                    Tri::False => {}
                }
            }
            if unknown {
                Tri::Unknown
            } else {
                Tri::False
            }
        }
        Node::Not { child } => !eval_node(plan, *child, values, scratch),
        Node::Cmp {
            op, left, right, ..
        } => match (resolve(left, values), resolve(right, values)) {
            (Some(a), Some(b)) => {
                if compare(*op, a, b) {
                    Tri::True
                } else {
                    Tri::False
                }
            }
            _ => Tri::Unknown,
        },
        Node::Cross { state, .. } => scratch
            .cross
            .get(*state as usize)
            .copied()
            .unwrap_or(Tri::Unknown),
    }
}

/// Short-circuiting evaluation for the hot path.
pub fn eval_fast(plan: &Plan, values: &[Option<Value>], scratch: &EvalScratch) -> Tri {
    eval_node(plan, plan.root, values, scratch)
}

/// Full evaluation recording every leaf rule result, for traces.
pub fn eval_detailed(
    plan: &Plan,
    values: &[Option<Value>],
    scratch: &EvalScratch,
    out: &mut Vec<RuleResult>,
) -> Tri {
    for (i, node) in plan.nodes.iter().enumerate() {
        match node {
            Node::Cmp {
                left, right, rule, ..
            } => {
                let (l, r) = (resolve(left, values), resolve(right, values));
                let result = eval_node(plan, i as u16, values, scratch);
                out.push(RuleResult {
                    rule: *rule,
                    left: l,
                    right: r,
                    result,
                });
            }
            Node::Cross {
                left,
                right,
                rule,
                state,
                ..
            } => {
                out.push(RuleResult {
                    rule: *rule,
                    left: resolve(left, values),
                    right: resolve(right, values),
                    result: scratch
                        .cross
                        .get(*state as usize)
                        .copied()
                        .unwrap_or(Tri::Unknown),
                });
            }
            _ => {}
        }
    }
    eval_fast(plan, values, scratch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile::{compile, parse_doc, CompileContext};
    use serde_json::json;

    fn plan(entry: serde_json::Value) -> crate::Compiled {
        let v = json!({
            "schemaVersion": 1, "name": "t",
            "universe": {"venues": ["fixture-pumpfun"], "quoteAssets": ["SOL"]},
            "entry": entry,
            "sizing": {"kind": "fixed_quote", "amountAtomic": "1"},
            "exits": {"maxHoldMs": 60000},
            "limits": {"maxOpenPositions": 1, "maxOrderQuoteAtomic": "1", "maxSlippageBps": 100, "maxDataAgeMs": 1000, "cooldownMs": 0},
            "costProfileId": "fixture-cost-v1"
        });
        compile(&parse_doc(&v).unwrap(), &CompileContext::default()).unwrap()
    }

    fn cmp(feature: &str, op: &str, v: f64) -> serde_json::Value {
        json!({"op": op, "left": {"feature": "swap_count", "windowMs": 60000}, "right": {"type": "count", "value": v}, "_f": feature})
            .as_object()
            .map(|o| {
                let mut o = o.clone();
                o.remove("_f");
                serde_json::Value::Object(o)
            })
            .unwrap()
    }

    #[test]
    fn three_valued_logic_tables() {
        let c = plan(
            json!({"op": "all", "children": [cmp("a", "gte", 10.0), {"op": "gte", "left": {"feature": "liquidity_quote"}, "right": {"type": "quote_atomic", "value": "100"}}]}),
        );
        let s = EvalScratch::default();
        // both known and true
        assert_eq!(
            eval_fast(
                &c.entry,
                &[Some(Value::Num(12.0)), Some(Value::Atomic(100))],
                &s
            ),
            Tri::True
        );
        // one false → false even if the other unknown
        assert_eq!(
            eval_fast(&c.entry, &[Some(Value::Num(5.0)), None], &s),
            Tri::False
        );
        // unknown never becomes false evidence
        assert_eq!(
            eval_fast(&c.entry, &[Some(Value::Num(12.0)), None], &s),
            Tri::Unknown
        );

        let any = plan(
            json!({"op": "any", "children": [cmp("a", "gte", 10.0), {"op": "gte", "left": {"feature": "liquidity_quote"}, "right": {"type": "quote_atomic", "value": "100"}}]}),
        );
        assert_eq!(
            eval_fast(&any.entry, &[None, Some(Value::Atomic(150))], &s),
            Tri::True
        );
        assert_eq!(
            eval_fast(&any.entry, &[Some(Value::Num(1.0)), None], &s),
            Tri::Unknown
        );
        assert_eq!(
            eval_fast(
                &any.entry,
                &[Some(Value::Num(1.0)), Some(Value::Atomic(99))],
                &s
            ),
            Tri::False
        );

        let not = plan(json!({"op": "not", "child": cmp("a", "gte", 10.0)}));
        assert_eq!(eval_fast(&not.entry, &[None], &s), Tri::Unknown);
        assert_eq!(
            eval_fast(&not.entry, &[Some(Value::Num(1.0))], &s),
            Tri::True
        );
    }

    #[test]
    fn atomic_comparison_is_exact() {
        let c = plan(
            json!({"op": "gt", "left": {"feature": "liquidity_quote"}, "right": {"type": "quote_atomic", "value": "9007199254740992"}}),
        );
        let s = EvalScratch::default();
        assert_eq!(
            eval_fast(&c.entry, &[Some(Value::Atomic(9007199254740993))], &s),
            Tri::True
        );
        assert_eq!(
            eval_fast(&c.entry, &[Some(Value::Atomic(9007199254740992))], &s),
            Tri::False
        );
    }

    #[test]
    fn crossover_requires_prior_and_current_values() {
        let c = plan(
            json!({"op": "crosses_above", "left": {"feature": "ema", "intervalMs": 60000, "period": 3}, "right": {"feature": "ema", "intervalMs": 60000, "period": 5}}),
        );
        let mut prev = vec![None; c.crossover_slots as usize];
        let mut s = EvalScratch::default();
        let step = |l: Option<f64>,
                    r: Option<f64>,
                    prev: &mut Vec<Option<(f64, f64)>>,
                    s: &mut EvalScratch| {
            let vals = [l.map(Value::Num), r.map(Value::Num)];
            update_crossovers(&c.entry, &vals, prev, s);
            eval_fast(&c.entry, &vals, s)
        };
        assert_eq!(step(Some(1.0), Some(2.0), &mut prev, &mut s), Tri::Unknown); // no prior
        assert_eq!(step(Some(2.0), Some(2.0), &mut prev, &mut s), Tri::False); // touching is not crossing
        assert_eq!(step(Some(3.0), Some(2.0), &mut prev, &mut s), Tri::True); // from equal to above counts
        assert_eq!(step(Some(4.0), Some(2.0), &mut prev, &mut s), Tri::False); // stays above: no new cross
        assert_eq!(step(None, Some(2.0), &mut prev, &mut s), Tri::Unknown); // gap
        assert_eq!(step(Some(1.0), Some(2.0), &mut prev, &mut s), Tri::Unknown); // gap reset memory
        assert_eq!(step(Some(5.0), Some(2.0), &mut prev, &mut s), Tri::True);
    }

    #[test]
    fn detailed_eval_reports_each_rule() {
        let c = plan(
            json!({"op": "all", "children": [cmp("a", "gte", 10.0), {"op": "gte", "left": {"feature": "liquidity_quote"}, "right": {"type": "quote_atomic", "value": "100"}}]}),
        );
        let s = EvalScratch::default();
        let mut out = vec![];
        let r = eval_detailed(
            &c.entry,
            &[Some(Value::Num(3.0)), Some(Value::Atomic(500))],
            &s,
            &mut out,
        );
        assert_eq!(r, Tri::False);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].result, Tri::False);
        assert_eq!(out[1].result, Tri::True);
    }
}
