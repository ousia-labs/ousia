use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AppLanguage {
    #[default]
    En,
    De,
    Fr,
    Es,
}

impl AppLanguage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::De => "de",
            Self::Fr => "fr",
            Self::Es => "es",
        }
    }

    pub fn from_str(value: &str) -> Result<Self> {
        serde_json::from_value(Value::String(value.to_string()))
            .with_context(|| format!("Unknown application language: {value}"))
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::De => "German",
            Self::Fr => "French",
            Self::Es => "Spanish",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InferenceProviderId {
    #[default]
    #[serde(rename = "openai")]
    OpenAi,
}

impl InferenceProviderId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OpenAi => "openai",
        }
    }

    pub fn from_str(value: &str) -> Result<Self> {
        serde_json::from_value(Value::String(value.to_string()))
            .with_context(|| format!("Unknown inference provider: {value}"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InferenceProvenance {
    pub provider: InferenceProviderId,
    pub model: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningEffort {
    Low,
    #[default]
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InferenceReadiness {
    SignedOut,
    SigningIn,
    Unavailable,
    Ready,
    Error,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InferenceState {
    pub label: String,
    pub readiness: InferenceReadiness,
    pub account_email: Option<String>,
    pub model: Option<String>,
    pub error: Option<String>,
    pub last_checked_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TurnRole {
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TurnMessage {
    pub role: TurnRole,
    pub content: String,
}

impl TurnMessage {
    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: TurnRole::User,
            content: content.into(),
        }
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: TurnRole::Assistant,
            content: content.into(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum TurnOutput {
    Text,
    JsonSchema { schema: Value },
}

#[derive(Debug, Clone)]
pub struct TurnRequest {
    pub instructions: String,
    pub messages: Vec<TurnMessage>,
    pub max_output_tokens: u32,
    pub reasoning_effort: ReasoningEffort,
    pub output: TurnOutput,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnResponse {
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct ConversationTurnRequest {
    pub thread_id: Option<String>,
    pub retired_thread_id: Option<String>,
    pub instructions: String,
    pub seed_messages: Vec<TurnMessage>,
    pub sync_messages: Vec<TurnMessage>,
    pub canonical_user_message_ids: Vec<String>,
    pub user_message_id: String,
    pub user_message: String,
    pub max_output_tokens: u32,
    pub reasoning_effort: ReasoningEffort,
    pub output: TurnOutput,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationTurnResponse {
    pub text: String,
    pub provider_thread_id: Option<String>,
    pub retired_provider_thread_id: Option<String>,
}
