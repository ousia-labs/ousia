use super::*;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RawReferencedReasoningMove {
    pub(super) key: String,
    pub(super) relation: SchemeKind,
    pub(super) conclusion_key: String,
    pub(super) stated_premise_keys: Vec<String>,
    pub(super) missing_premises: Vec<RawMissingPremise>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RawAnchoredProposition {
    #[serde(default)]
    pub(super) key: Option<String>,
    pub(super) text: String,
    pub(super) draft_anchor: String,
    #[serde(default)]
    pub(super) paragraph_id: Option<String>,
    #[serde(default)]
    pub(super) qualification_anchors: Vec<RawQualificationAnchor>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RawQualificationAnchor {
    pub(super) paragraph_id: String,
    pub(super) quote: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RawMissingPremise {
    pub(super) text: String,
    pub(super) why_needed: String,
    pub(super) risk: RiskLevel,
    pub(super) verification_mode: VerificationMode,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RawMissingPremiseReference {
    pub(super) reasoning_move_key: String,
    pub(super) missing_premise_index: usize,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RawDocumentView {
    pub(super) kind: DocumentViewKind,
    pub(super) cause_sources: Vec<CauseLens>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RawIntegratedAnalysis {
    #[serde(default)]
    pub(super) progress_summary: String,
    pub(super) propositions: Vec<RawAnchoredProposition>,
    pub(super) reasoning_moves: Vec<RawReferencedReasoningMove>,
    pub(super) paragraph_coverage: Vec<RawParagraphCoverage>,
    pub(super) document_views: Vec<RawDocumentView>,
    pub(super) argument_findings: Vec<RawLocalArgumentFinding>,
    pub(super) views: Vec<RawLocalCauseView>,
    pub(super) final_assessment: Value,
    pub(super) assessment_revisions: Vec<RawAssessmentRevisionNote>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CoverageRole {
    Represented,
    Context,
    Repetition,
    Illustration,
    UnrepresentedReasoning,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RawParagraphCoverage {
    pub(super) paragraph_id: String,
    pub(super) role: CoverageRole,
    pub(super) proposition_keys: Vec<String>,
    pub(super) reasoning_move_keys: Vec<String>,
    pub(super) note: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ParagraphCoverage {
    pub paragraph_id: String,
    pub source_span: SourceSpan,
    pub role: CoverageRole,
    pub proposition_ids: Vec<NodeId>,
    pub scheme_ids: Vec<NodeId>,
    pub note: String,
}

#[derive(Debug, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(super) enum RawLocalArgumentFinding {
    MissingPremise {
        reasoning_move_key: String,
        missing_premise_index: usize,
        opening: String,
    },
    UnsupportedClaim {
        proposition_key: String,
        opening: String,
        risk: RiskLevel,
        verification_mode: Option<VerificationMode>,
    },
    ScopeLeap {
        reasoning_move_key: String,
        opening: String,
        risk: RiskLevel,
        verification_mode: Option<VerificationMode>,
    },
    IrrelevantSupport {
        reasoning_move_key: String,
        opening: String,
        risk: RiskLevel,
        verification_mode: Option<VerificationMode>,
    },
    RestrictedAlternatives {
        reasoning_move_key: String,
        opening: String,
        risk: RiskLevel,
        verification_mode: Option<VerificationMode>,
    },
    UnansweredObjection {
        reasoning_move_key: String,
        anchor_proposition_key: String,
        opening: String,
        risk: RiskLevel,
        verification_mode: Option<VerificationMode>,
    },
    Contradiction {
        proposition_keys: Vec<String>,
        reasoning_move_keys: Vec<String>,
        anchor_proposition_key: String,
        opening: String,
        risk: RiskLevel,
        verification_mode: Option<VerificationMode>,
    },
    MeaningShift {
        proposition_keys: Vec<String>,
        reasoning_move_keys: Vec<String>,
        anchor_proposition_key: String,
        opening: String,
        risk: RiskLevel,
        verification_mode: Option<VerificationMode>,
    },
    CircularSupport {
        reasoning_move_keys: Vec<String>,
        opening: String,
        risk: RiskLevel,
        verification_mode: Option<VerificationMode>,
    },
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RawLocalCauseView {
    pub(super) cause: CauseLens,
    pub(super) proposition_keys: Vec<String>,
    pub(super) reasoning_move_keys: Vec<String>,
    pub(super) related_missing_premises: Vec<RawMissingPremiseReference>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AssessmentRevisionScope {
    Why,
    What,
    Needs,
    How,
    GlobalFit,
}

impl AssessmentRevisionScope {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Why => "why",
            Self::What => "what",
            Self::Needs => "needs",
            Self::How => "how",
            Self::GlobalFit => "global_fit",
        }
    }

    pub(super) fn path_prefix(self) -> &'static str {
        match self {
            Self::Why => "/lenses/why",
            Self::What => "/lenses/what",
            Self::Needs => "/lenses/needs",
            Self::How => "/lenses/how",
            Self::GlobalFit => "/globalFit",
        }
    }

    pub(super) fn contains_path(self, path: &str) -> bool {
        let prefix = self.path_prefix();
        path == prefix || path.starts_with(&format!("{prefix}/"))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RawAssessmentRevisionNote {
    pub(super) scope: AssessmentRevisionScope,
    pub(super) explanation: String,
    pub(super) source_anchors: Vec<String>,
    pub(super) proposition_keys: Vec<String>,
    pub(super) reasoning_move_keys: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AssessmentRevisionNote {
    pub scope: AssessmentRevisionScope,
    pub fields: Vec<String>,
    pub explanation: String,
    pub source_anchors: Vec<String>,
    pub proposition_keys: Vec<String>,
    pub reasoning_move_keys: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PartialArgumentAnalysis {
    pub(super) graph: ArgumentGraph,
    pub(super) inferences: Vec<ArgumentInference>,
    #[serde(skip)]
    pub(super) proposition_refs: HashMap<String, NodeId>,
    #[serde(skip)]
    pub(super) scheme_refs: HashMap<String, NodeId>,
    #[serde(skip)]
    pub(super) unavailable_local_keys: HashSet<String>,
}

#[derive(Debug)]
pub(crate) struct ArgumentExtraction {
    pub analysis: DocumentArgumentAnalysis,
    pub final_assessment: Assessment,
    pub assessment_revisions: Vec<AssessmentRevisionNote>,
    pub revision_warnings: Vec<String>,
    pub paragraph_coverage: Vec<ParagraphCoverage>,
    pub repaired: bool,
    pub draft_hash: String,
    pub raw_argument_response: String,
    pub raw_integrated_responses: Vec<String>,
    pub raw_diagnostic_response: String,
    pub diagnostic_progress_summary: String,
    #[cfg(test)]
    pub argument_repaired: bool,
    #[cfg(test)]
    pub diagnostic_repaired: bool,
}
