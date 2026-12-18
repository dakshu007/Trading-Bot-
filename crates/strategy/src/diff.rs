//! Semantic diff between two strategy documents, expressed in rules and
//! parameters rather than raw JSON lines.

use crate::compile::{compile, CompileContext};
use crate::describe::policy_lines;
use crate::schema::StrategyDoc;
use serde::Serialize;

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DiffItem {
    pub change: String,
    pub area: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

fn rule_lines(doc: &StrategyDoc) -> Vec<(String, String)> {
    match compile(doc, &CompileContext::default()) {
        Ok(c) => c
            .rules
            .into_iter()
            .map(|r| (r.group, r.description))
            .collect(),
        Err(_) => vec![],
    }
}

pub fn semantic_diff(a: &StrategyDoc, b: &StrategyDoc) -> Vec<DiffItem> {
    let mut out = Vec::new();
    let ra = rule_lines(a);
    let rb = rule_lines(b);
    for r in &ra {
        if !rb.contains(r) {
            out.push(DiffItem {
                change: "removed".into(),
                area: format!("{} rule", r.0),
                before: Some(r.1.clone()),
                after: None,
            });
        }
    }
    for r in &rb {
        if !ra.contains(r) {
            out.push(DiffItem {
                change: "added".into(),
                area: format!("{} rule", r.0),
                before: None,
                after: Some(r.1.clone()),
            });
        }
    }
    if a.entry.op != b.entry.op && !ra.is_empty() {
        out.push(DiffItem {
            change: "changed".into(),
            area: "entry logic".into(),
            before: Some(a.entry.op.to_uppercase()),
            after: Some(b.entry.op.to_uppercase()),
        });
    }
    let pa = policy_lines(a);
    let pb = policy_lines(b);
    for p in &pa {
        if !pb.contains(p) {
            out.push(DiffItem {
                change: "removed".into(),
                area: "policy".into(),
                before: Some(p.clone()),
                after: None,
            });
        }
    }
    for p in &pb {
        if !pa.contains(p) {
            out.push(DiffItem {
                change: "added".into(),
                area: "policy".into(),
                before: None,
                after: Some(p.clone()),
            });
        }
    }
    if a.name != b.name {
        out.push(DiffItem {
            change: "changed".into(),
            area: "name".into(),
            before: Some(a.name.clone()),
            after: Some(b.name.clone()),
        });
    }
    if a.universe != b.universe {
        out.push(DiffItem {
            change: "changed".into(),
            area: "universe".into(),
            before: Some(a.universe.venues.join(", ")),
            after: Some(b.universe.venues.join(", ")),
        });
    }
    if a.cost_profile_id != b.cost_profile_id {
        out.push(DiffItem {
            change: "changed".into(),
            area: "cost profile".into(),
            before: Some(a.cost_profile_id.clone()),
            after: Some(b.cost_profile_id.clone()),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::templates::templates;

    #[test]
    fn diff_detects_changed_exit() {
        let a = templates()[0].doc.clone();
        let mut b = a.clone();
        b.exits.stop_loss_bps = Some(500);
        let d = semantic_diff(&a, &b);
        assert!(d.iter().any(
            |x| x.change == "removed" && x.before.as_deref().unwrap_or("").contains("down 8%")
        ));
        assert!(d
            .iter()
            .any(|x| x.change == "added" && x.after.as_deref().unwrap_or("").contains("down 5%")));
        assert!(semantic_diff(&a, &a).is_empty());
    }
}
