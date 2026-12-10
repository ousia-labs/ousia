pub(crate) mod arguments;
pub(crate) mod assessment;
pub(crate) mod assessment_contract;
pub(crate) mod bundled;
pub(crate) mod change;
pub(crate) mod conversation;
pub(crate) mod expression;
pub(crate) mod feedback_style;
mod grounding;
pub(crate) mod overview;
pub(crate) mod paragraph_links;
pub(crate) mod progress;
pub(crate) mod recording;
pub(crate) mod runs;
pub(crate) mod source_paragraphs;
pub(crate) mod store;
pub(crate) mod types;

use std::collections::HashMap;
use std::str::FromStr;

use anyhow::{anyhow, Context, Result};
use ousia_argument_graph::{
    ArgumentFeedbackKind, ArgumentFinding, CauseView, DocumentArgumentAnalysis, DocumentView,
    DocumentViewKind, NodeId, RiskLevel,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use uuid::Uuid;

use self::arguments::{self as argument_extract, ArgumentExtraction};
use self::change::{
    self as analysis_change, AnalysisComparisonSnapshot, PerspectiveChanges,
    PerspectiveComparisonState,
};
use self::conversation as analysis_conversation;
use self::expression::{ExpressionAnalysis, ExpressionFinding};
use self::progress::{refresh_stage_plan, AnalysisProgressReporter, AnalysisProgressStage};
use crate::analysis::types::{
    AnalysisConversationContext, AnalysisLayer, AnalysisPerspective, AnalysisSnapshot, Assessment,
    AssessmentState, AssumptionVerificationMode, CauseLens, DocumentAnalysis, DocumentFeedbackKind,
    ExpressionFeedbackKind, FeedbackAnchor, FeedbackDependencies, FeedbackItem, FeedbackScope,
    FeedbackStatus, LensHealth,
};
use crate::document;
use crate::inference::{
    AppLanguage, InferenceExecutor, InferenceProvenance, InferenceProviderId, InferenceService,
};
use crate::storage::db;
use crate::storage::paths;

const CONTEXT_CHAR_LIMIT: usize = 80;
const CURRENT_ANALYSIS_VERSION: u32 = 17;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CurrentAnalysisPayload {
    version: u32,
    #[serde(default)]
    source_title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    overview: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    guided_opening: Option<String>,
    argument_analysis: DocumentArgumentAnalysis,
    expression_findings: Vec<ExpressionFinding>,
    cause_assessments: HashMap<CauseLens, LensHealth>,
    raw_argument_response: String,
    raw_diagnostic_response: String,
    raw_expression_response: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredFeedbackItem {
    item: FeedbackItem,
    dependencies: FeedbackDependencies,
    argument_weight: i64,
}

#[derive(Debug, Clone)]
pub(crate) struct StoredAnalysisSnapshot {
    pub snapshot: AnalysisSnapshot,
    payload: CurrentAnalysisPayload,
    feedback: Vec<StoredFeedbackItem>,
}

mod persistence;
pub use persistence::mark_overview_revealed;
mod report;
mod snapshot;
mod workflow;

#[cfg(test)]
mod tests;

pub(crate) use grounding::{
    conversation_checkpoint, load_selected_snapshot_for_conversation, resolve_conversation_context,
};
use persistence::{
    load_selected_with_connection, persist_snapshot_with_connection, public_snapshot,
    set_feedback_status_with_connection,
};
#[cfg(test)]
use persistence::{parse_stored_payload, snapshot_matches};
#[cfg(test)]
use report::append_paragraph_coverage_report;
use report::{assessment_field_changes, write_analysis_debug_report};
use snapshot::{
    build_pending_snapshot, comparison_snapshot_from_pending, comparison_snapshot_from_stored,
};
pub use workflow::{load_selected_snapshot, refresh_analysis_with_progress, set_feedback_status};

#[derive(Debug)]
struct PendingAnalysisSnapshot {
    id: String,
    document_id: String,
    draft_hash: String,
    source_text: String,
    assessment_run_id: String,
    assessment: Assessment,
    assessment_raw_response: String,
    provenance: InferenceProvenance,
    language: AppLanguage,
    document_analysis: DocumentAnalysis,
    payload: CurrentAnalysisPayload,
    feedback: Vec<StoredFeedbackItem>,
    perspective_changes: PerspectiveChanges,
    created_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AnalysisDebugReport {
    run_id: String,
    outcome: String,
    document_id: String,
    title: String,
    source: String,
    source_hash: String,
    provenance: InferenceProvenance,
    language: AppLanguage,
    requested_reasoning: HashMap<String, String>,
    effective_reasoning: Option<String>,
    elapsed_ms: u128,
    assessment_repaired: bool,
    integrated_analysis_repaired: bool,
    initial_assessment: Assessment,
    final_assessment: Assessment,
    assessment_changes: Vec<AssessmentFieldChange>,
    assessment_revisions: Vec<argument_extract::AssessmentRevisionNote>,
    revision_warnings: Vec<String>,
    paragraph_coverage: Vec<argument_extract::ParagraphCoverage>,
    argument_analysis: DocumentArgumentAnalysis,
    raw_assessment_responses: Vec<String>,
    raw_integrated_responses: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AssessmentFieldChange {
    path: String,
    before: serde_json::Value,
    after: serde_json::Value,
}

#[derive(Debug)]
struct RankedFeedback {
    score: i64,
    inference_order: usize,
    stored: StoredFeedbackItem,
}
