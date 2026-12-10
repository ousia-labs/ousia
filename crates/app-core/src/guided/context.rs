use super::GuidedConversation;
use crate::{
    conversation::{self, Cycle, Focus},
    document::GuidedDocument,
};
use anyhow::{anyhow, bail, Result};
use ousia_inference::{AppLanguage, TurnMessage, TurnRequest};
use serde_json::{json, Value};

pub use conversation::context::{AnalysisCheckpoint, PreparedTurn};

pub fn proposal_outcomes(state: &GuidedConversation) -> Value {
    json!(state
        .proposals
        .iter()
        .filter(|p| p.snapshot_id == state.snapshot_id)
        .map(|p| json!({"id":p.id,"status":p.status,"edits":p.edits,"moves":p.moves}))
        .collect::<Vec<_>>())
}

pub struct TurnContext<'a> {
    pub state: &'a GuidedConversation,
    pub cycle: &'a Cycle,
    pub document: &'a GuidedDocument,
    pub checkpoint: &'a AnalysisCheckpoint,
    pub language: AppLanguage,
}

pub fn validate_input<'a>(request_id: &str, input: &'a str) -> Result<&'a str> {
    uuid::Uuid::parse_str(request_id).map_err(|_| anyhow!("guided.invalidRequest"))?;
    let message = input.trim();
    if message.is_empty() || message.chars().count() > 8_000 {
        bail!("guided.messageLength");
    }
    Ok(message)
}

pub fn prepare(context: TurnContext<'_>, request_id: &str, input: &str) -> Result<PreparedTurn> {
    validate_input(request_id, input)?;
    if context.state.snapshot_id != context.checkpoint.snapshot_id
        || context.state.document_id != context.cycle.document_id
    {
        bail!("guided.analysisChanged");
    }
    conversation::context::prepare(
        conversation::context::TurnContext {
            cycle: context.cycle,
            document: context.document,
            checkpoint: context.checkpoint,
            focus: Focus::guided(&context.state.id),
            proposal_outcomes: proposal_outcomes(context.state),
            language: context.language,
        },
        request_id,
        input,
    )
}

pub fn repair_request(
    original: &PreparedTurn,
    response: &str,
    error: &anyhow::Error,
) -> TurnRequest {
    let request = &original.request;
    let mut messages = request.seed_messages.clone();
    messages.extend([TurnMessage::user(&request.user_message), TurnMessage::assistant(response),
        TurnMessage::user(format!("Repair this response once. Validation error: {error}. Return valid JSON using exact current paragraph text; use empty edits and moves if no valid proposal can be made."))]);
    TurnRequest {
        instructions: request.instructions.clone(),
        messages,
        max_output_tokens: request.max_output_tokens,
        reasoning_effort: request.reasoning_effort,
        output: request.output.clone(),
    }
}
