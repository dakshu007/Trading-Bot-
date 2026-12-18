//! Canonical strategy language: schema, validation/compilation to a bounded
//! instruction plan, three-valued evaluation, readable descriptions and
//! semantic diffs. Strategy documents are data, never executable code.

pub mod catalog;
pub mod compile;
pub mod describe;
pub mod diff;
pub mod eval;
pub mod schema;
pub mod templates;

pub use catalog::{feature_catalog, FeatureKey, FeatureSpec, Unit, Value};
pub use compile::{
    compile, CompileContext, Compiled, Issue, Node, Plan, RuleInfo, Slot, ValidationReport,
};
pub use diff::{semantic_diff, DiffItem};
pub use eval::{CmpOp, EvalScratch, RuleResult, Tri};
pub use schema::*;

pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_DEPTH: usize = 8;
pub const MAX_NODES: usize = 64;
pub const MAX_FEATURES: usize = 24;
