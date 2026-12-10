use super::edits::{ParagraphEdit, ParagraphMove};
use crate::document::{GuidedDocument, ParagraphReference};
use ousia_inference::{AppLanguage, InferenceProvenance};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuidedMessage {
    pub id: String,
    pub role: String,
    pub text: String,
    pub references: Vec<ParagraphReference>,
    pub snapshot_id: String,
    pub origin: String,
    pub timestamp: String,
    pub provenance: Option<InferenceProvenance>,
    pub language: Option<AppLanguage>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProposalStatus {
    Pending,
    Kept,
    Rejected,
    Superseded,
    Stale,
    Undone,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    pub id: String,
    pub message_id: String,
    pub snapshot_id: String,
    pub before: GuidedDocument,
    pub after: GuidedDocument,
    pub edits: Vec<ParagraphEdit>,
    pub moves: Vec<ParagraphMove>,
    pub status: ProposalStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuidedConversation {
    pub id: String,
    pub document_id: String,
    pub snapshot_id: String,
    pub messages: Vec<GuidedMessage>,
    pub proposals: Vec<Proposal>,
    pub revealed_message_ids: Vec<String>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RevisionAction {
    Keep,
    Reject,
    Undo,
}

impl GuidedConversation {
    pub fn new(document_id: &str, snapshot_id: &str) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            document_id: document_id.into(),
            snapshot_id: snapshot_id.into(),
            messages: vec![],
            proposals: vec![],
            revealed_message_ids: vec![],
        }
    }
    pub fn pending(&self) -> bool {
        self.proposals
            .iter()
            .any(|p| matches!(p.status, ProposalStatus::Pending | ProposalStatus::Stale))
    }
    pub fn contains_reply(&self, request_id: &str) -> bool {
        self.messages
            .iter()
            .any(|m| m.id == format!("reply:{request_id}"))
    }
    pub fn can_undo(&self, current: &GuidedDocument) -> bool {
        self.proposals
            .iter()
            .rev()
            .find(|p| p.status == ProposalStatus::Kept)
            .is_some_and(|p| p.after.revision == current.revision)
    }
}
