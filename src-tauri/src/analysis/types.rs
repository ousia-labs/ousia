use std::collections::HashMap;
use std::fmt::{Display, Formatter};
use std::str::FromStr;

pub use ousia_argument_graph::{
    ArgumentFeedbackKind, CauseAdequacy, CauseArticulation, CauseLens, RiskLevel,
    VerificationMode as AssumptionVerificationMode,
};
use serde::{Deserialize, Serialize};

use crate::document::types::ParagraphReference;
use crate::inference::InferenceProvenance;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackScope {
    Document,
    Section,
    Text,
}

impl FeedbackScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Document => "document",
            Self::Section => "section",
            Self::Text => "text",
        }
    }
}

impl Display for FeedbackScope {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for FeedbackScope {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "document" => Ok(Self::Document),
            "section" => Ok(Self::Section),
            "text" => Ok(Self::Text),
            other => Err(format!("Unknown feedback scope: {other}")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnalysisLayer {
    Document,
    Argument,
    Cause,
    Expression,
}

impl AnalysisLayer {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Document => "document",
            Self::Argument => "argument",
            Self::Cause => "cause",
            Self::Expression => "expression",
        }
    }
}

impl Display for AnalysisLayer {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for AnalysisLayer {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "document" => Ok(Self::Document),
            "argument" => Ok(Self::Argument),
            "cause" => Ok(Self::Cause),
            "expression" => Ok(Self::Expression),
            other => Err(format!("Unknown analysis layer: {other}")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExpressionFeedbackKind {
    BuriedPoint,
    OverloadedParagraph,
    OverloadedSentence,
    AbstractLanguage,
    Repetition,
    UnclearReference,
    WeakOrdering,
}

impl ExpressionFeedbackKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BuriedPoint => "buried_point",
            Self::OverloadedParagraph => "overloaded_paragraph",
            Self::OverloadedSentence => "overloaded_sentence",
            Self::AbstractLanguage => "abstract_language",
            Self::Repetition => "repetition",
            Self::UnclearReference => "unclear_reference",
            Self::WeakOrdering => "weak_ordering",
        }
    }
}

impl Display for ExpressionFeedbackKind {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ExpressionFeedbackKind {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "buried_point" => Ok(Self::BuriedPoint),
            "overloaded_paragraph" => Ok(Self::OverloadedParagraph),
            "overloaded_sentence" => Ok(Self::OverloadedSentence),
            "abstract_language" => Ok(Self::AbstractLanguage),
            "repetition" => Ok(Self::Repetition),
            "unclear_reference" => Ok(Self::UnclearReference),
            "weak_ordering" => Ok(Self::WeakOrdering),
            other => Err(format!("Unknown expression feedback kind: {other}")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentFeedbackKind {
    Coherence,
    Cohesion,
}

impl DocumentFeedbackKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Coherence => "coherence",
            Self::Cohesion => "cohesion",
        }
    }
}

impl Display for DocumentFeedbackKind {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for DocumentFeedbackKind {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "coherence" => Ok(Self::Coherence),
            "cohesion" => Ok(Self::Cohesion),
            other => Err(format!("Unknown document feedback kind: {other}")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnalysisPerspective {
    Coherence,
    Cohesion,
    Why,
    What,
    Needs,
    How,
}

impl AnalysisPerspective {
    pub const fn all() -> [Self; 6] {
        [
            Self::Coherence,
            Self::Cohesion,
            Self::Why,
            Self::What,
            Self::Needs,
            Self::How,
        ]
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Coherence => "coherence",
            Self::Cohesion => "cohesion",
            Self::Why => "why",
            Self::What => "what",
            Self::Needs => "needs",
            Self::How => "how",
        }
    }

    pub fn from_document_kind(kind: DocumentFeedbackKind) -> Self {
        match kind {
            DocumentFeedbackKind::Coherence => Self::Coherence,
            DocumentFeedbackKind::Cohesion => Self::Cohesion,
        }
    }

    pub fn from_cause(cause: CauseLens) -> Self {
        match cause {
            CauseLens::Why => Self::Why,
            CauseLens::What => Self::What,
            CauseLens::Needs => Self::Needs,
            CauseLens::How => Self::How,
        }
    }
}

impl Display for AnalysisPerspective {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackStatus {
    Active,
    Outdated,
    Resolved,
    Dismissed,
}

impl FeedbackStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Outdated => "outdated",
            Self::Resolved => "resolved",
            Self::Dismissed => "dismissed",
        }
    }
}

impl Display for FeedbackStatus {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for FeedbackStatus {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "active" => Ok(Self::Active),
            "outdated" => Ok(Self::Outdated),
            "resolved" => Ok(Self::Resolved),
            "dismissed" => Ok(Self::Dismissed),
            other => Err(format!("Unknown feedback status: {other}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedbackAnchor {
    pub start: usize,
    pub end: usize,
    pub quote: String,
    pub prefix: String,
    pub suffix: String,
    pub paragraph_index: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedbackDependencies {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor_node_id: Option<String>,
    pub cause_lenses: Vec<CauseLens>,
    pub proposition_ids: Vec<String>,
    pub scheme_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedbackItem {
    pub id: String,
    pub snapshot_id: String,
    pub scope: FeedbackScope,
    pub layer: AnalysisLayer,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document_kind: Option<DocumentFeedbackKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub argument_kind: Option<ArgumentFeedbackKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expression_kind: Option<ExpressionFeedbackKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<CauseLens>,
    pub finding: String,
    pub explanation: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub question: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub risk: Option<RiskLevel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verification_mode: Option<AssumptionVerificationMode>,
    pub rank: u32,
    pub status: FeedbackStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<FeedbackAnchor>,
    pub dependencies: FeedbackDependencies,
    pub created_at: String,
    pub updated_at: String,
}

impl FeedbackItem {
    pub fn perspective(&self) -> Option<AnalysisPerspective> {
        match self.layer {
            AnalysisLayer::Document => self
                .document_kind
                .map(AnalysisPerspective::from_document_kind),
            AnalysisLayer::Cause => self.cause.map(AnalysisPerspective::from_cause),
            AnalysisLayer::Argument | AnalysisLayer::Expression => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentAnalysis {
    pub summary: String,
    pub coherence: String,
    pub cohesion: String,
    pub tensions: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recommended_cause: Option<RecommendedLens>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisSnapshot {
    pub id: String,
    pub document_id: String,
    pub draft_hash: String,
    pub source_text: String,
    pub source_title: String,
    pub assessment_run_id: String,
    pub analysis_version: u32,
    pub provenance: InferenceProvenance,
    pub language: crate::inference::AppLanguage,
    pub document_analysis: DocumentAnalysis,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub argument_analysis: Option<ousia_argument_graph::DocumentArgumentAnalysis>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overview: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overview_references: Vec<ParagraphReference>,
    #[serde(default)]
    pub overview_revealed: bool,
    pub feedback_items: Vec<FeedbackItem>,
    pub created_at: String,
    pub is_current: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum AnalysisConversationContext {
    Perspective { perspective: AnalysisPerspective },
    Feedback { feedback_id: String },
}

impl AnalysisConversationContext {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Perspective { .. } => "perspective",
            Self::Feedback { .. } => "feedback",
        }
    }

    pub fn key(&self) -> &str {
        match self {
            Self::Perspective { perspective } => perspective.as_str(),
            Self::Feedback { feedback_id } => feedback_id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnalysisConversationMessageOrigin {
    AnalysisFeedback,
    AnalysisUpdate,
    AnalysisUnchanged,
    ConversationTurn,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisConversationMessage {
    #[serde(default)]
    pub id: String,
    pub role: String,
    pub origin: AnalysisConversationMessageOrigin,
    pub text: String,
    #[serde(default)]
    pub references: Vec<ParagraphReference>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_excerpt: Option<String>,
    pub timestamp: String,
    pub snapshot_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draft_hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provenance: Option<InferenceProvenance>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<crate::inference::AppLanguage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisConversationState {
    pub id: String,
    pub document_id: String,
    pub snapshot_id: String,
    pub context: AnalysisConversationContext,
    #[serde(default)]
    pub messages: Vec<AnalysisConversationMessage>,
    #[serde(default)]
    pub revealed_message_ids: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecommendedLens {
    pub lens: CauseLens,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LensHealth {
    pub lens: CauseLens,
    pub summary: String,
    pub opening: String,
    pub articulation: CauseArticulation,
    pub adequacy: CauseAdequacy,
    pub risk: RiskLevel,
    pub watchouts: Vec<String>,
    pub tensions: Vec<String>,
}

pub(crate) fn cause_opening_uses_internal_label(value: &str) -> bool {
    let words = value
        .trim_start()
        .to_ascii_lowercase()
        .split_whitespace()
        .take(2)
        .map(ToOwned::to_owned)
        .collect::<Vec<_>>();
    if words.len() < 2 {
        return false;
    }
    matches!(
        (words[0].as_str(), words[1].as_str()),
        ("the", "why")
            | ("the", "what")
            | ("the", "needs")
            | ("the", "how")
            | ("the", "telos")
            | ("the", "form")
            | ("the", "material")
            | ("the", "efficient")
            | ("why", "cause")
            | ("what", "cause")
            | ("needs", "cause")
            | ("how", "cause")
    )
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalFit {
    pub summary: String,
    pub coherence: String,
    pub cohesion: String,
    pub tensions: Vec<String>,
    pub recommended_lens: Option<RecommendedLens>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Assessment {
    pub lenses: HashMap<CauseLens, LensHealth>,
    pub global_fit: GlobalFit,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssessmentState {
    pub document_id: String,
    pub current_draft_hash: String,
    pub current_assessment_run_id: Option<String>,
    pub assessment_draft_hash: Option<String>,
    pub assessment_provenance: Option<InferenceProvenance>,
    pub assessment_language: Option<crate::inference::AppLanguage>,
    pub dirty_since_assessment: bool,
    pub lenses: HashMap<CauseLens, LensHealth>,
    pub global_fit: GlobalFit,
}

#[cfg(test)]
mod tests {
    use super::cause_opening_uses_internal_label;

    #[test]
    fn detects_cause_openings_that_expose_internal_labels() {
        assert!(cause_opening_uses_internal_label(
            "The what appears to be a product."
        ));
        assert!(cause_opening_uses_internal_label(
            "  the efficient cause is unclear."
        ));
        assert!(cause_opening_uses_internal_label("How cause is missing."));
        assert!(!cause_opening_uses_internal_label(
            "Harbor appears to be a reminder product."
        ));
    }
}
