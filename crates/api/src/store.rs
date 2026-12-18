//! Workspace-scoped persistence: an append-only JSONL journal replayed on
//! startup (V1 local substitute for PostgreSQL; see docs/decisions/0002).
//! Strategy versions, audit events, stop state and run results are never
//! rewritten in place.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use studio_strategy::StrategyDoc;

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionRec {
    pub version: u32,
    pub hash: String,
    pub doc: StrategyDoc,
    pub created_ms: u64,
    pub parent: Option<u32>,
    pub note: String,
    pub source: String,
    #[serde(default)]
    pub provenance: Option<Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StrategyRec {
    pub id: String,
    pub workspace: String,
    pub name: String,
    pub created_ms: u64,
    pub versions: Vec<VersionRec>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEvent {
    pub id: u64,
    pub t_ms: u64,
    pub workspace: String,
    pub action: String,
    pub target: String,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeploymentRec {
    pub id: String,
    pub workspace: String,
    pub strategy_id: String,
    pub version: u32,
    pub hash: String,
    pub created_ms: u64,
    pub status: String,
    pub rehearsal: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
pub enum Record {
    Strategy {
        rec: StrategyRec,
    },
    Version {
        strategy_id: String,
        rec: VersionRec,
    },
    Audit {
        rec: AuditEvent,
    },
    EmergencyStop {
        workspace: String,
        engaged: bool,
        t_ms: u64,
        reason: String,
    },
    Run {
        id: String,
        workspace: String,
        kind: String,
        meta: Value,
    },
    Deployment {
        rec: DeploymentRec,
    },
    DeploymentStatus {
        id: String,
        status: String,
        t_ms: u64,
    },
}

#[derive(Default)]
pub struct Store {
    pub strategies: BTreeMap<String, StrategyRec>,
    pub audit: Vec<AuditEvent>,
    pub emergency: BTreeMap<String, bool>,
    pub runs: BTreeMap<String, (String, String, Value)>,
    pub deployments: BTreeMap<String, DeploymentRec>,
    pub seq: u64,
    dir: Option<PathBuf>,
}

impl Store {
    pub fn open(dir: Option<PathBuf>) -> anyhow::Result<Self> {
        let mut s = Store {
            dir: dir.clone(),
            ..Default::default()
        };
        if let Some(d) = &dir {
            fs::create_dir_all(d.join("runs"))?;
            let path = d.join("journal.jsonl");
            if path.exists() {
                let f = fs::File::open(&path)?;
                for (i, line) in BufReader::new(f).lines().enumerate() {
                    let line = line?;
                    if line.trim().is_empty() {
                        continue;
                    }
                    match serde_json::from_str::<Record>(&line) {
                        Ok(r) => s.apply(r),
                        Err(e) => tracing::warn!("journal line {} unreadable: {e}", i + 1),
                    }
                }
            }
        }
        // IDs are issued from `seq` but not every issued ID produces a record;
        // never reuse an ID that already exists after a restart.
        let max_id = s
            .strategies
            .keys()
            .chain(s.runs.keys())
            .chain(s.deployments.keys())
            .filter_map(|id| id.rsplit('_').next()?.parse::<u64>().ok())
            .max()
            .unwrap_or(0);
        s.seq = s.seq.max(max_id);
        Ok(s)
    }

    fn apply(&mut self, r: Record) {
        self.seq += 1;
        match r {
            Record::Strategy { rec } => {
                self.strategies.insert(rec.id.clone(), rec);
            }
            Record::Version { strategy_id, rec } => {
                if let Some(s) = self.strategies.get_mut(&strategy_id) {
                    s.name = rec.doc.name.clone();
                    s.versions.push(rec);
                }
            }
            Record::Audit { rec } => self.audit.push(rec),
            Record::EmergencyStop {
                workspace, engaged, ..
            } => {
                self.emergency.insert(workspace, engaged);
            }
            Record::Run {
                id,
                workspace,
                kind,
                meta,
            } => {
                self.runs.insert(id, (workspace, kind, meta));
            }
            Record::Deployment { rec } => {
                self.deployments.insert(rec.id.clone(), rec);
            }
            Record::DeploymentStatus { id, status, .. } => {
                if let Some(d) = self.deployments.get_mut(&id) {
                    d.status = status;
                }
            }
        }
    }

    /// Durably append then apply. The journal write happens first.
    pub fn commit(&mut self, r: Record) -> anyhow::Result<()> {
        if let Some(d) = &self.dir {
            let mut f = OpenOptions::new()
                .create(true)
                .append(true)
                .open(d.join("journal.jsonl"))?;
            writeln!(f, "{}", serde_json::to_string(&r)?)?;
            f.sync_data()?;
        }
        self.apply(r);
        Ok(())
    }

    pub fn next_id(&mut self, prefix: &str) -> String {
        self.seq += 1;
        format!("{prefix}_{:06}", self.seq)
    }

    pub fn audit(
        &mut self,
        workspace: &str,
        action: &str,
        target: &str,
        detail: impl Into<String>,
    ) {
        let rec = AuditEvent {
            id: self.audit.len() as u64 + 1,
            t_ms: now_ms(),
            workspace: workspace.into(),
            action: action.into(),
            target: target.into(),
            detail: detail.into(),
        };
        let _ = self.commit(Record::Audit { rec });
    }

    pub fn save_run_result(&self, id: &str, json: &Value) {
        if let Some(d) = &self.dir {
            let _ = fs::write(
                d.join("runs").join(format!("{id}.json")),
                serde_json::to_vec(json).unwrap_or_default(),
            );
        }
    }

    pub fn load_run_result(&self, id: &str) -> Option<Value> {
        let d = self.dir.as_ref()?;
        if !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return None;
        }
        let bytes = fs::read(d.join("runs").join(format!("{id}.json"))).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    pub fn emergency(&self, ws: &str) -> bool {
        self.emergency.get(ws).copied().unwrap_or(false)
    }
}
