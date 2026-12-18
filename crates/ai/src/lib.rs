//! Model orchestration boundary. The default provider is a deterministic
//! mock that maps documented sample intents to structured proposals; no
//! model is called. Real providers are typed but unavailable until the
//! owner configures credentials in a later phase. Every proposal must pass
//! the deterministic compiler before it can be saved.

pub mod evals;
pub mod mock;
pub mod nlp;
pub mod prompts;

use serde::{Deserialize, Serialize};
use studio_strategy::StrategyDoc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    Deep,
    Balanced,
    Fast,
}

impl Profile {
    pub fn label(&self) -> &'static str {
        match self {
            Profile::Deep => "Deep research",
            Profile::Balanced => "Balanced",
            Profile::Fast => "Fast",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelConfig {
    pub provider: String,
    pub opus: String,
    pub sonnet: String,
    pub haiku: String,
}

impl Default for ModelConfig {
    fn default() -> Self {
        ModelConfig {
            provider: "mock".into(),
            opus: "claude-opus-5-5".into(),
            sonnet: "claude-sonnet-5-5".into(),
            haiku: "claude-haiku-5-5".into(),
        }
    }
}

impl ModelConfig {
    pub fn model_for(&self, p: Profile) -> &str {
        match p {
            Profile::Deep => &self.opus,
            Profile::Balanced => &self.sonnet,
            Profile::Fast => &self.haiku,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantRequest {
    pub message: String,
    #[serde(default)]
    pub current: Option<StrategyDoc>,
    #[serde(default)]
    pub profile: Option<Profile>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResponseStatus {
    Proposal,
    NeedsClarification,
    Unsupported,
    Error,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Provenance {
    pub provider: String,
    pub mock: bool,
    pub profile: Profile,
    pub profile_label: String,
    pub routed_model_id: String,
    pub routing_reason: String,
    pub prompt_version: String,
    pub schema_version: u32,
    pub task: String,
    pub latency_us: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantResponse {
    pub status: ResponseStatus,
    pub summary: String,
    pub assumptions: Vec<String>,
    pub questions: Vec<String>,
    pub proposed_strategy: Option<StrategyDoc>,
    pub warnings: Vec<String>,
    pub evidence_refs: Vec<String>,
    pub provenance: Provenance,
}

/// Explicit per-task routing. Users may override the profile.
pub fn route(req: &AssistantRequest) -> (Profile, String, &'static str) {
    let task = if req.current.is_some() && nlp::looks_like_edit(&req.message) {
        "edit_strategy"
    } else if nlp::looks_like_question(&req.message) {
        "explain"
    } else {
        "generate_strategy"
    };
    if let Some(p) = req.profile {
        return (p, "user-selected profile".into(), task);
    }
    let words = req.message.split_whitespace().count();
    let (p, why) = match task {
        "explain" => (Profile::Fast, "short explanation task"),
        "edit_strategy" if words < 25 => {
            (Profile::Balanced, "structured edit of an existing version")
        }
        _ if words > 60 => (Profile::Deep, "long or complex intent"),
        _ => (Profile::Balanced, "default structured strategy generation"),
    };
    (p, why.into(), task)
}

/// Typed provider interface. Only the mock is implemented in this phase.
pub trait ModelProvider: Send + Sync {
    fn name(&self) -> &'static str;
    fn available(&self) -> Result<(), String>;
    fn respond(&self, req: &AssistantRequest, cfg: &ModelConfig) -> AssistantResponse;
}

/// Placeholder for the Anthropic Messages API adapter (Milestone F).
pub struct AnthropicProvider;

impl AnthropicProvider {
    pub const UNAVAILABLE: &'static str = "unavailable: external model calls are disabled in the local phase; configure ANTHROPIC_API_KEY server-side during the integration milestone";
}
