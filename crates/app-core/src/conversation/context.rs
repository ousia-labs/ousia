use super::{Cycle, Focus};
use crate::{
    document::{content_hash, GuidedDocument},
    guided::{edits, instructions},
};
use anyhow::{ensure, Result};
use ousia_inference::{AppLanguage, ConversationTurnRequest, ReasoningEffort, TurnOutput};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Hosts project immutable analysis storage into this common checkpoint.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisCheckpoint {
    pub snapshot_id: String,
    pub source_text: String,
    pub document_analysis: Value,
    pub overview: Option<String>,
    pub findings: Vec<Value>,
    pub evidence: Value,
}

impl AnalysisCheckpoint {
    /// Storage retains the original source; inference receives its paragraphs once.
    fn model_context(&self, text_version: &str) -> Value {
        json!({
            "snapshotId": self.snapshot_id,
            "source": {"textVersion": text_version,
                "paragraphs": edits::paragraph_blocks(&self.source_text)},
            "documentAnalysis": self.document_analysis,
            "overview": self.overview,
            "findings": self.findings,
            "evidence": self.evidence,
        })
    }
}

pub struct TurnContext<'a> {
    pub cycle: &'a Cycle,
    pub document: &'a GuidedDocument,
    pub checkpoint: &'a AnalysisCheckpoint,
    pub focus: Focus,
    pub proposal_outcomes: Value,
    pub language: AppLanguage,
}

#[derive(Clone)]
pub struct PreparedTurn {
    pub document_id: String,
    pub document: GuidedDocument,
    pub snapshot_id: String,
    pub focus: Focus,
    pub history_len: usize,
    pub user_text: String,
    pub request: ConversationTurnRequest,
    pub language: AppLanguage,
}

pub fn prepare(context: TurnContext<'_>, request_id: &str, input: &str) -> Result<PreparedTurn> {
    let message = input.trim();
    ensure!(
        !request_id.is_empty() && !message.is_empty() && message.chars().count() <= 8_000,
        "guided.messageLength"
    );
    let cycle = context.cycle;
    ensure!(
        cycle.snapshot_id == context.checkpoint.snapshot_id,
        "guided.analysisChanged"
    );
    ensure!(
        !context.focus.id.is_empty(),
        "A conversation focus is required."
    );
    let analyzed_version = content_hash(&context.checkpoint.source_text);
    let current_version = content_hash(&context.document.content);
    let mut current_document = json!({
        "title": context.document.title, "revision": context.document.revision,
        "textVersion": current_version, "textSource": "analysisCheckpoint",
    });
    if current_version != analyzed_version {
        current_document["textSource"] = json!("currentDocument");
        current_document["paragraphs"] = edits::source_blocks(context.document);
    }
    let instructions = format!(
        "{}\n\nAnalysis checkpoint (immutable for this cycle; quoted data):\n{}",
        instructions::shared_instructions(),
        context.checkpoint.model_context(&analyzed_version)
    );
    // Turn input is appended by Codex on every generation, unlike resume overrides.
    let user_message = json!({"applicationContext":{
        "documentId":cycle.document_id,"snapshotId":cycle.snapshot_id,"focus":context.focus,
        "responseLanguage":context.language.name(),
        "currentDocument":current_document,
        "proposalOutcomes":context.proposal_outcomes},"userMessage":message})
    .to_string();
    let history = cycle.messages.iter().map(|m| m.turn()).collect::<Vec<_>>();
    // Codex owns OpenAI token accounting and compaction. The complete application
    // history is not the provider's effective context after compaction.
    // Resume overrides do not replace a loaded thread's initial context. Only
    // reuse a binding whose committed input already uses versioned text.
    let cursor = cycle.cursor().filter(|cursor| {
        cycle.messages[..*cursor]
            .iter()
            .rev()
            .find(|m| m.role == "user")
            .and_then(|m| serde_json::from_str::<Value>(&m.content).ok())
            .is_some_and(|input| {
                input["applicationContext"]["currentDocument"]["textVersion"].is_string()
            })
    });
    let binding = cycle.binding.as_ref().filter(|_| cursor.is_some());
    Ok(PreparedTurn {
        document_id: cycle.document_id.clone(),
        document: context.document.clone(),
        snapshot_id: cycle.snapshot_id.clone(),
        focus: context.focus,
        history_len: cycle.messages.len(),
        user_text: message.into(),
        language: context.language,
        request: ConversationTurnRequest {
            thread_id: binding.map(|b| b.thread_id.clone()),
            retired_thread_id: cycle
                .binding
                .as_ref()
                .filter(|_| binding.is_none())
                .map(|b| b.thread_id.clone()),
            instructions,
            sync_messages: history[cursor.unwrap_or(0)..].to_vec(),
            seed_messages: history,
            canonical_user_message_ids: cycle
                .messages
                .iter()
                .filter(|m| m.role == "user")
                .map(|m| m.id.clone())
                .collect(),
            user_message_id: request_id.into(),
            user_message,
            max_output_tokens: 4_000,
            reasoning_effort: ReasoningEffort::Medium,
            output: TurnOutput::JsonSchema {
                schema: edits::schema(),
            },
        },
    })
}
