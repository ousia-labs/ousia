use serde::{Deserialize, Serialize};

use crate::inference::WorkingMode;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentListItem {
    pub id: String,
    pub title: String,
    pub draft_number: i64,
    pub active_branch_id: String,
    pub branches: Vec<DocumentBranchListItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentBranchListItem {
    pub id: String,
    pub parent_id: Option<String>,
    pub branch_number: i64,
    pub label: Option<String>,
    pub title: String,
    pub working_mode: WorkingMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchCreationResult {
    pub idea_id: String,
    pub branch_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchDeletionResult {
    pub idea_id: String,
    pub deleted_branch_ids: Vec<String>,
    pub active_branch_id: String,
}

pub use ousia_app_core::document::{ParagraphReference, ParagraphReferenceTarget};
