use crate::{
    ArgumentGraph, AtomRole, CauseLens, GraphValidationError, MissingPremise, Node, NodeId,
    PropositionOrigin, RiskLevel, SchemeKind, VerificationMode,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentArgumentAnalysis {
    pub graph: ArgumentGraph,
    pub inferences: Vec<ArgumentInference>,
    pub document_views: Vec<DocumentView>,
    pub argument_findings: Vec<ArgumentFinding>,
    pub cause_views: Vec<CauseView>,
}

impl DocumentArgumentAnalysis {
    pub fn validate(&self, source: &str) -> Result<(), AnalysisValidationError> {
        self.graph
            .validate_against_source(source)
            .map_err(AnalysisValidationError::Graph)?;

        let mut inference_schemes = HashSet::new();
        for inference in &self.inferences {
            if !inference_schemes.insert(inference.scheme_id.clone()) {
                return Err(AnalysisValidationError::DuplicateInference(
                    inference.scheme_id.clone(),
                ));
            }
            if self.graph.scheme(&inference.scheme_id).is_none() {
                return Err(AnalysisValidationError::InvalidInferenceScheme(
                    inference.scheme_id.clone(),
                ));
            }
            if self.graph.atom(&inference.conclusion_id).is_none()
                || !self
                    .graph
                    .has_edge(&inference.scheme_id, &inference.conclusion_id)
            {
                return Err(AnalysisValidationError::InvalidInferenceConclusion(
                    inference.conclusion_id.clone(),
                ));
            }

            let mut declared_inputs = HashSet::new();
            for premise_id in &inference.premise_ids {
                if !declared_inputs.insert(premise_id.clone()) {
                    return Err(AnalysisValidationError::DuplicateInferencePremise(
                        premise_id.clone(),
                    ));
                }
                let Some(premise) = self.graph.atom(premise_id) else {
                    return Err(AnalysisValidationError::InvalidInferencePremise(
                        premise_id.clone(),
                    ));
                };
                if premise.origin == PropositionOrigin::Missing
                    || !self.graph.has_edge(premise_id, &inference.scheme_id)
                {
                    return Err(AnalysisValidationError::InvalidInferencePremise(
                        premise_id.clone(),
                    ));
                }
            }

            for missing in &inference.missing_premises {
                if missing.why_needed.trim().is_empty() {
                    return Err(AnalysisValidationError::EmptyWhyNeeded(
                        missing.proposition_id.clone(),
                    ));
                }
                let Some(proposition) = self.graph.atom(&missing.proposition_id) else {
                    return Err(AnalysisValidationError::InvalidMissingProposition(
                        missing.proposition_id.clone(),
                    ));
                };
                if proposition.role != AtomRole::Assumption
                    || proposition.origin != PropositionOrigin::Missing
                    || !self
                        .graph
                        .has_edge(&missing.proposition_id, &inference.scheme_id)
                {
                    return Err(AnalysisValidationError::InvalidMissingProposition(
                        missing.proposition_id.clone(),
                    ));
                }
                if !declared_inputs.insert(missing.proposition_id.clone()) {
                    return Err(AnalysisValidationError::DuplicateInferencePremise(
                        missing.proposition_id.clone(),
                    ));
                }
            }

            let connected_inputs = self
                .graph
                .incoming_edges(&inference.scheme_id)
                .into_iter()
                .filter_map(|edge| self.graph.atom(&edge.from).map(|_| edge.from.clone()))
                .collect::<HashSet<_>>();
            if connected_inputs != declared_inputs {
                return Err(AnalysisValidationError::InferenceInputsMismatch(
                    inference.scheme_id.clone(),
                ));
            }
        }

        for node in &self.graph.nodes {
            if let Node::Scheme(scheme) = node {
                if !inference_schemes.contains(&scheme.id) {
                    return Err(AnalysisValidationError::SchemeHasNoInference(
                        scheme.id.clone(),
                    ));
                }
            }
        }

        let expected_document_kinds = DocumentViewKind::all();
        if self.document_views.len() != expected_document_kinds.len() {
            return Err(AnalysisValidationError::InvalidDocumentViewCount(
                self.document_views.len(),
            ));
        }
        for (index, view) in self.document_views.iter().enumerate() {
            let expected = expected_document_kinds[index];
            if view.kind != expected {
                return Err(AnalysisValidationError::DocumentViewOutOfOrder {
                    expected,
                    actual: view.kind,
                });
            }
            validate_document_view(view)?;
        }

        if let Some(error) = argument_finding_errors(
            &self.graph,
            &self.inferences,
            source,
            &self.argument_findings,
        )
        .into_iter()
        .next()
        {
            return Err(error);
        }

        let expected_causes = CauseLens::all();
        if self.cause_views.len() != expected_causes.len() {
            return Err(AnalysisValidationError::InvalidCauseViewCount(
                self.cause_views.len(),
            ));
        }
        for (index, view) in self.cause_views.iter().enumerate() {
            if view.cause != expected_causes[index] {
                return Err(AnalysisValidationError::CauseViewOutOfOrder {
                    expected: expected_causes[index],
                    actual: view.cause,
                });
            }
            validate_cause_view(&self.graph, &self.inferences, view)?;
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentViewKind {
    Coherence,
    Cohesion,
}

impl DocumentViewKind {
    pub const fn all() -> [Self; 2] {
        [Self::Coherence, Self::Cohesion]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Coherence => "coherence",
            Self::Cohesion => "cohesion",
        }
    }
}

impl fmt::Display for DocumentViewKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentView {
    pub kind: DocumentViewKind,
    pub cause_sources: Vec<CauseLens>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArgumentInference {
    pub scheme_id: NodeId,
    pub premise_ids: Vec<NodeId>,
    pub conclusion_id: NodeId,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing_premises: Vec<MissingPremise>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArgumentFeedbackKind {
    MissingPremise,
    UnsupportedClaim,
    ScopeLeap,
    Contradiction,
    CircularSupport,
    UnansweredObjection,
    MeaningShift,
    IrrelevantSupport,
    RestrictedAlternatives,
}

impl ArgumentFeedbackKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MissingPremise => "missing_premise",
            Self::UnsupportedClaim => "unsupported_claim",
            Self::ScopeLeap => "scope_leap",
            Self::Contradiction => "contradiction",
            Self::CircularSupport => "circular_support",
            Self::UnansweredObjection => "unanswered_objection",
            Self::MeaningShift => "meaning_shift",
            Self::IrrelevantSupport => "irrelevant_support",
            Self::RestrictedAlternatives => "restricted_alternatives",
        }
    }
}

impl fmt::Display for ArgumentFeedbackKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for ArgumentFeedbackKind {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "missing_premise" => Ok(Self::MissingPremise),
            "unsupported_claim" => Ok(Self::UnsupportedClaim),
            "scope_leap" => Ok(Self::ScopeLeap),
            "contradiction" => Ok(Self::Contradiction),
            "circular_support" => Ok(Self::CircularSupport),
            "unanswered_objection" => Ok(Self::UnansweredObjection),
            "meaning_shift" => Ok(Self::MeaningShift),
            "irrelevant_support" => Ok(Self::IrrelevantSupport),
            "restricted_alternatives" => Ok(Self::RestrictedAlternatives),
            other => Err(format!("Unknown argument feedback kind: {other}")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArgumentFinding {
    pub kind: ArgumentFeedbackKind,
    pub opening: String,
    pub risk: RiskLevel,
    pub anchor_proposition_id: NodeId,
    pub proposition_ids: Vec<NodeId>,
    pub scheme_ids: Vec<NodeId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verification_mode: Option<VerificationMode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CauseView {
    pub cause: CauseLens,
    pub proposition_ids: Vec<NodeId>,
    pub scheme_ids: Vec<NodeId>,
    pub related_missing_proposition_ids: Vec<NodeId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CauseArticulation {
    Absent,
    Implicit,
    Explicit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CauseAdequacy {
    Sufficient,
    Underdefined,
    Inconsistent,
    Disconnected,
    NotRequired,
}

fn validate_document_view(view: &DocumentView) -> Result<(), AnalysisValidationError> {
    let mut causes = HashSet::new();
    if view.cause_sources.is_empty()
        || view
            .cause_sources
            .iter()
            .any(|cause| !causes.insert(*cause))
    {
        return Err(AnalysisValidationError::InvalidDocumentCauseSources(
            view.kind,
        ));
    }
    Ok(())
}

/// Collect independent finding errors after graph/inference construction succeeds.
pub fn argument_finding_errors(
    graph: &ArgumentGraph,
    inferences: &[ArgumentInference],
    source: &str,
    findings: &[ArgumentFinding],
) -> Vec<AnalysisValidationError> {
    let mut errors = Vec::new();
    let mut finding_keys = HashSet::new();
    for finding in findings {
        if let Err(error) = validate_argument_finding(graph, inferences, source, finding) {
            errors.push(error);
            continue;
        }
        let mut proposition_ids = finding.proposition_ids.clone();
        proposition_ids.sort_by(|left, right| left.as_str().cmp(right.as_str()));
        let mut scheme_ids = finding.scheme_ids.clone();
        scheme_ids.sort_by(|left, right| left.as_str().cmp(right.as_str()));
        if !finding_keys.insert((finding.kind, proposition_ids, scheme_ids)) {
            errors.push(AnalysisValidationError::DuplicateArgumentFinding(
                finding.kind,
            ));
        }
    }
    errors
}

fn validate_argument_finding(
    graph: &ArgumentGraph,
    inferences: &[ArgumentInference],
    source: &str,
    finding: &ArgumentFinding,
) -> Result<(), AnalysisValidationError> {
    if finding.opening.trim().is_empty() {
        return Err(AnalysisValidationError::EmptyArgumentOpening(finding.kind));
    }

    let Some(anchor) = graph.atom(&finding.anchor_proposition_id) else {
        return Err(AnalysisValidationError::InvalidArgumentAnchor {
            kind: finding.kind,
            node_id: finding.anchor_proposition_id.clone(),
        });
    };
    let has_source = anchor.origin == PropositionOrigin::Stated
        && anchor.source_spans.iter().any(|span| {
            source
                .get(span.start..span.end)
                .is_some_and(|quote| !quote.trim().is_empty())
        });
    if !has_source
        || !finding
            .proposition_ids
            .contains(&finding.anchor_proposition_id)
    {
        return Err(AnalysisValidationError::InvalidArgumentAnchor {
            kind: finding.kind,
            node_id: finding.anchor_proposition_id.clone(),
        });
    }

    let mut proposition_ids = HashSet::new();
    for id in &finding.proposition_ids {
        if !proposition_ids.insert(id.clone()) || graph.atom(id).is_none() {
            return Err(AnalysisValidationError::InvalidArgumentProposition {
                kind: finding.kind,
                node_id: id.clone(),
            });
        }
    }
    let mut scheme_ids = HashSet::new();
    for id in &finding.scheme_ids {
        if !scheme_ids.insert(id.clone()) || graph.scheme(id).is_none() {
            return Err(AnalysisValidationError::InvalidArgumentScheme {
                kind: finding.kind,
                node_id: id.clone(),
            });
        }
    }

    let invalid_shape = || AnalysisValidationError::InvalidArgumentFindingShape(finding.kind);
    match finding.kind {
        ArgumentFeedbackKind::MissingPremise => {
            let [scheme_id] = finding.scheme_ids.as_slice() else {
                return Err(invalid_shape());
            };
            let Some(inference) = inferences
                .iter()
                .find(|inference| inference.scheme_id == *scheme_id)
            else {
                return Err(invalid_shape());
            };
            let missing_ids = finding
                .proposition_ids
                .iter()
                .filter(|id| {
                    inference
                        .missing_premises
                        .iter()
                        .any(|missing| missing.proposition_id.as_str() == id.as_str())
                })
                .collect::<Vec<_>>();
            let [missing_id] = missing_ids.as_slice() else {
                return Err(invalid_shape());
            };
            let missing = inference
                .missing_premises
                .iter()
                .find(|missing| missing.proposition_id.as_str() == missing_id.as_str())
                .expect("missing premise ID came from the inference");
            let mut expected = inference.premise_ids.clone();
            expected.push(missing.proposition_id.clone());
            expected.push(inference.conclusion_id.clone());
            if finding.anchor_proposition_id != inference.conclusion_id
                || !same_ids(&finding.proposition_ids, &expected)
                || finding.risk != missing.risk
                || finding.verification_mode != Some(missing.verification_mode)
            {
                return Err(invalid_shape());
            }
        }
        ArgumentFeedbackKind::UnsupportedClaim => {
            let invalid_claim = |reason: String| AnalysisValidationError::InvalidUnsupportedClaim {
                proposition_id: finding.anchor_proposition_id.clone(),
                reason,
            };
            let [claim_id] = finding.proposition_ids.as_slice() else {
                return Err(invalid_claim(format!(
                    "expected exactly one stated proposition in propositionIds, received {}",
                    finding.proposition_ids.len()
                )));
            };
            if !finding.scheme_ids.is_empty() {
                return Err(invalid_claim(format!(
                    "schemeIds must be empty, received [{}]; a finding about an inference must use the corresponding inference-specific kind",
                    format_node_ids(&finding.scheme_ids)
                )));
            }
            let proposition = graph
                .atom(claim_id)
                .expect("finding references validated atoms");
            if proposition.origin != PropositionOrigin::Stated
                || !matches!(proposition.role, AtomRole::Claim | AtomRole::Premise)
            {
                return Err(invalid_claim(
                    "the proposition must be a stated assertion (claim or premise)".to_string(),
                ));
            }
            if let Some(inference) = inferences.iter().find(|inference| {
                inference.conclusion_id == *claim_id
                    && graph
                        .scheme(&inference.scheme_id)
                        .is_some_and(|scheme| scheme.kind == SchemeKind::Support)
            }) {
                return Err(invalid_claim(format!(
                    "the proposition is the conclusion of modeled support {}; support records the author's attempted reason, not proof that it is sound. Diagnose the specific inference defect with its evidence. Preserve source-grounded reasoning when repairing the finding",
                    inference.scheme_id
                )));
            }
            if let Some(inference) = inferences.iter().find(|inference| {
                inference.conclusion_id == *claim_id && !inference.missing_premises.is_empty()
            }) {
                return Err(invalid_claim(format!(
                    "the proposition is the conclusion of inference {} with reconstructed missing premises; diagnose the specific gap rather than reporting an assertion with no support path",
                    inference.scheme_id
                )));
            }
        }
        ArgumentFeedbackKind::ScopeLeap => {
            let [scheme_id] = finding.scheme_ids.as_slice() else {
                return Err(invalid_shape());
            };
            let Some(inference) = inferences
                .iter()
                .find(|inference| inference.scheme_id == *scheme_id)
            else {
                return Err(invalid_shape());
            };
            let mut expected = inference.premise_ids.clone();
            expected.push(inference.conclusion_id.clone());
            if finding.anchor_proposition_id != inference.conclusion_id
                || !same_ids(&finding.proposition_ids, &expected)
            {
                return Err(invalid_shape());
            }
        }
        ArgumentFeedbackKind::Contradiction => {
            if finding.proposition_ids.len() < 2
                || finding.proposition_ids.iter().any(|id| {
                    graph
                        .atom(id)
                        .is_none_or(|atom| atom.origin != PropositionOrigin::Stated)
                })
                || finding.scheme_ids.iter().any(|scheme_id| {
                    inferences
                        .iter()
                        .find(|inference| inference.scheme_id == *scheme_id)
                        .is_none_or(|inference| {
                            !finding.proposition_ids.contains(&inference.conclusion_id)
                                || inference
                                    .premise_ids
                                    .iter()
                                    .any(|id| !finding.proposition_ids.contains(id))
                        })
                })
            {
                return Err(invalid_shape());
            }
        }
        ArgumentFeedbackKind::CircularSupport => {
            if !is_verified_support_cycle(graph, inferences, finding) {
                return Err(invalid_shape());
            }
        }
        ArgumentFeedbackKind::UnansweredObjection => {
            let [scheme_id] = finding.scheme_ids.as_slice() else {
                return Err(AnalysisValidationError::InvalidUnansweredObjection(
                    format!(
                        "schemeIds must contain exactly one attack scheme; received [{}]",
                        format_node_ids(&finding.scheme_ids)
                    ),
                ));
            };
            let Some(inference) = inferences
                .iter()
                .find(|inference| inference.scheme_id == *scheme_id)
            else {
                return Err(AnalysisValidationError::InvalidUnansweredObjection(
                    format!("scheme {scheme_id} has no canonical inference"),
                ));
            };
            let is_attack = graph
                .scheme(scheme_id)
                .is_some_and(|scheme| scheme.kind == SchemeKind::Attack);
            if !is_attack {
                return Err(AnalysisValidationError::InvalidUnansweredObjection(
                    format!("scheme {scheme_id} is not an attack scheme"),
                ));
            }
            let mut expected = inference.premise_ids.clone();
            expected.push(inference.conclusion_id.clone());
            if !same_ids(&finding.proposition_ids, &expected) {
                return Err(AnalysisValidationError::InvalidUnansweredObjection(
                    format!(
                        "propositionIds must contain exactly inference.premiseIds plus inference.conclusionId: expected [{}], received [{}]; do not include missingPremise.propositionId",
                        format_node_ids(&expected),
                        format_node_ids(&finding.proposition_ids)
                    ),
                ));
            }
            let response = inferences.iter().find(|candidate| {
                candidate.scheme_id != *scheme_id
                    && graph
                        .scheme(&candidate.scheme_id)
                        .is_some_and(|scheme| scheme.kind == SchemeKind::Attack)
                    && inference.premise_ids.contains(&candidate.conclusion_id)
            });
            if let Some(response) = response {
                return Err(AnalysisValidationError::InvalidUnansweredObjection(
                    format!(
                        "attack scheme {} is a modeled response because it targets an objection premise",
                        response.scheme_id
                    ),
                ));
            }
        }
        ArgumentFeedbackKind::MeaningShift => {
            if finding.proposition_ids.len() < 2
                || finding.scheme_ids.is_empty()
                || finding.proposition_ids.iter().any(|id| {
                    graph
                        .atom(id)
                        .is_none_or(|atom| atom.origin != PropositionOrigin::Stated)
                })
                || finding.scheme_ids.iter().any(|scheme_id| {
                    inferences
                        .iter()
                        .find(|inference| inference.scheme_id == *scheme_id)
                        .is_none_or(|inference| {
                            !finding.proposition_ids.contains(&inference.conclusion_id)
                                || inference
                                    .premise_ids
                                    .iter()
                                    .any(|id| !finding.proposition_ids.contains(id))
                        })
                })
            {
                return Err(invalid_shape());
            }
        }
        ArgumentFeedbackKind::IrrelevantSupport | ArgumentFeedbackKind::RestrictedAlternatives => {
            let [scheme_id] = finding.scheme_ids.as_slice() else {
                return Err(invalid_shape());
            };
            let Some(inference) = inferences
                .iter()
                .find(|inference| inference.scheme_id == *scheme_id)
            else {
                return Err(invalid_shape());
            };
            let mut expected = inference.premise_ids.clone();
            expected.push(inference.conclusion_id.clone());
            let scheme_kind = graph
                .scheme(scheme_id)
                .map(|scheme| &scheme.kind)
                .ok_or_else(invalid_shape)?;
            if finding.anchor_proposition_id != inference.conclusion_id
                || !same_ids(&finding.proposition_ids, &expected)
                || (finding.kind == ArgumentFeedbackKind::IrrelevantSupport
                    && scheme_kind != &SchemeKind::Support)
                || (finding.kind == ArgumentFeedbackKind::RestrictedAlternatives
                    && scheme_kind == &SchemeKind::Attack)
            {
                return Err(invalid_shape());
            }
        }
    }
    Ok(())
}

fn same_ids(left: &[NodeId], right: &[NodeId]) -> bool {
    left.len() == right.len()
        && left.iter().collect::<HashSet<_>>() == right.iter().collect::<HashSet<_>>()
}

fn format_node_ids(ids: &[NodeId]) -> String {
    ids.iter()
        .map(NodeId::as_str)
        .collect::<Vec<_>>()
        .join(", ")
}

fn is_verified_support_cycle(
    graph: &ArgumentGraph,
    inferences: &[ArgumentInference],
    finding: &ArgumentFinding,
) -> bool {
    let count = finding.proposition_ids.len();
    if count < 2
        || finding.scheme_ids.len() != count
        || finding.anchor_proposition_id != finding.proposition_ids[0]
    {
        return false;
    }
    finding
        .scheme_ids
        .iter()
        .enumerate()
        .all(|(index, scheme_id)| {
            let from = &finding.proposition_ids[index];
            let to = &finding.proposition_ids[(index + 1) % count];
            graph
                .scheme(scheme_id)
                .is_some_and(|scheme| scheme.kind == SchemeKind::Support)
                && inferences.iter().any(|inference| {
                    inference.scheme_id == *scheme_id
                        && inference.premise_ids.contains(from)
                        && inference.conclusion_id == *to
                })
        })
}

fn validate_cause_view(
    graph: &ArgumentGraph,
    inferences: &[ArgumentInference],
    view: &CauseView,
) -> Result<(), AnalysisValidationError> {
    let mut proposition_ids = HashSet::new();
    for id in &view.proposition_ids {
        if !proposition_ids.insert(id.clone()) || graph.atom(id).is_none() {
            return Err(AnalysisValidationError::InvalidCauseProposition {
                cause: view.cause,
                node_id: id.clone(),
            });
        }
    }

    let mut scheme_ids = HashSet::new();
    for id in &view.scheme_ids {
        if !scheme_ids.insert(id.clone()) || graph.scheme(id).is_none() {
            return Err(AnalysisValidationError::InvalidCauseScheme {
                cause: view.cause,
                node_id: id.clone(),
            });
        }
    }

    let mut related_ids = HashSet::new();
    for id in &view.related_missing_proposition_ids {
        let valid_missing = related_ids.insert(id.clone())
            && graph
                .atom(id)
                .is_some_and(|atom| atom.origin == PropositionOrigin::Missing);
        let belongs_to_referenced_inference = inferences.iter().any(|inference| {
            view.scheme_ids.contains(&inference.scheme_id)
                && inference
                    .missing_premises
                    .iter()
                    .any(|missing| missing.proposition_id == *id)
        });
        if !valid_missing || !belongs_to_referenced_inference {
            return Err(AnalysisValidationError::InvalidRelatedMissingProposition {
                cause: view.cause,
                node_id: id.clone(),
            });
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnalysisValidationError {
    Graph(GraphValidationError),
    DuplicateInference(NodeId),
    DuplicateInferencePremise(NodeId),
    InvalidInferenceScheme(NodeId),
    InvalidInferencePremise(NodeId),
    InvalidInferenceConclusion(NodeId),
    InferenceInputsMismatch(NodeId),
    SchemeHasNoInference(NodeId),
    EmptyWhyNeeded(NodeId),
    InvalidMissingProposition(NodeId),
    InvalidDocumentViewCount(usize),
    DocumentViewOutOfOrder {
        expected: DocumentViewKind,
        actual: DocumentViewKind,
    },
    InvalidDocumentCauseSources(DocumentViewKind),
    DuplicateArgumentFinding(ArgumentFeedbackKind),
    EmptyArgumentOpening(ArgumentFeedbackKind),
    InvalidArgumentAnchor {
        kind: ArgumentFeedbackKind,
        node_id: NodeId,
    },
    InvalidArgumentProposition {
        kind: ArgumentFeedbackKind,
        node_id: NodeId,
    },
    InvalidArgumentScheme {
        kind: ArgumentFeedbackKind,
        node_id: NodeId,
    },
    InvalidArgumentFindingShape(ArgumentFeedbackKind),
    InvalidUnsupportedClaim {
        proposition_id: NodeId,
        reason: String,
    },
    InvalidUnansweredObjection(String),
    InvalidCauseViewCount(usize),
    CauseViewOutOfOrder {
        expected: CauseLens,
        actual: CauseLens,
    },
    InvalidCauseProposition {
        cause: CauseLens,
        node_id: NodeId,
    },
    InvalidCauseScheme {
        cause: CauseLens,
        node_id: NodeId,
    },
    InvalidRelatedMissingProposition {
        cause: CauseLens,
        node_id: NodeId,
    },
}

impl fmt::Display for AnalysisValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Graph(error) => write!(f, "invalid argument graph: {error}"),
            Self::DuplicateInference(id) => write!(f, "scheme {id} has more than one inference"),
            Self::DuplicateInferencePremise(id) => {
                write!(f, "inference repeats premise {id}")
            }
            Self::InvalidInferenceScheme(id) => {
                write!(f, "inference references invalid scheme {id}")
            }
            Self::InvalidInferencePremise(id) => {
                write!(f, "inference references invalid premise {id}")
            }
            Self::InvalidInferenceConclusion(id) => {
                write!(f, "inference references invalid conclusion {id}")
            }
            Self::InferenceInputsMismatch(id) => {
                write!(f, "inference {id} inputs do not match its graph edges")
            }
            Self::SchemeHasNoInference(id) => {
                write!(f, "scheme {id} has no canonical inference record")
            }
            Self::EmptyWhyNeeded(id) => {
                write!(f, "missing proposition {id} has no justification")
            }
            Self::InvalidMissingProposition(id) => {
                write!(f, "missing premise references invalid proposition {id}")
            }
            Self::InvalidDocumentViewCount(count) => write!(
                f,
                "analysis must contain two document views, received {count}"
            ),
            Self::DocumentViewOutOfOrder { expected, actual } => {
                write!(f, "document view must be {expected}, received {actual}")
            }
            Self::InvalidDocumentCauseSources(kind) => {
                write!(f, "{kind} document view needs unique cause sources")
            }
            Self::DuplicateArgumentFinding(kind) => {
                write!(f, "analysis repeats {kind:?} argument feedback")
            }
            Self::EmptyArgumentOpening(kind) => {
                write!(f, "{kind:?} argument opening cannot be empty")
            }
            Self::InvalidArgumentAnchor { kind, node_id } => {
                write!(f, "{kind:?} argument finding has invalid anchor {node_id}")
            }
            Self::InvalidArgumentProposition { kind, node_id } => write!(
                f,
                "{kind:?} argument finding references invalid proposition {node_id}"
            ),
            Self::InvalidArgumentScheme { kind, node_id } => write!(
                f,
                "{kind:?} argument finding references invalid scheme {node_id}"
            ),
            Self::InvalidArgumentFindingShape(kind) => {
                write!(f, "{kind:?} argument finding does not match the graph")
            }
            Self::InvalidUnsupportedClaim {
                proposition_id,
                reason,
            } => {
                write!(
                    f,
                    "UnsupportedClaim finding at {proposition_id} is invalid: {reason}"
                )
            }
            Self::InvalidUnansweredObjection(reason) => {
                write!(
                    f,
                    "UnansweredObjection argument finding is invalid: {reason}"
                )
            }
            Self::InvalidCauseViewCount(count) => {
                write!(
                    f,
                    "analysis must contain four cause views, received {count}"
                )
            }
            Self::CauseViewOutOfOrder { expected, actual } => {
                write!(f, "cause view must be {expected}, received {actual}")
            }
            Self::InvalidCauseProposition { cause, node_id } => {
                write!(
                    f,
                    "{cause} cause view references invalid proposition {node_id}"
                )
            }
            Self::InvalidCauseScheme { cause, node_id } => {
                write!(f, "{cause} cause view references invalid scheme {node_id}")
            }
            Self::InvalidRelatedMissingProposition { cause, node_id } => write!(
                f,
                "{cause} cause grounding references unrelated missing proposition {node_id}"
            ),
        }
    }
}

impl std::error::Error for AnalysisValidationError {}
