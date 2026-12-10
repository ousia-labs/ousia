mod analysis;
mod atom;
mod cause;
mod edge;
mod graph;
mod id;
mod missing_premise;
mod scheme;
mod source;
mod validation;

pub use analysis::{
    argument_finding_errors, AnalysisValidationError, ArgumentFeedbackKind, ArgumentFinding,
    ArgumentInference, CauseAdequacy, CauseArticulation, CauseView, DocumentArgumentAnalysis,
    DocumentView, DocumentViewKind,
};
pub use atom::{AtomNode, AtomRole, Node, PropositionOrigin};
pub use cause::CauseLens;
pub use edge::Edge;
pub use graph::ArgumentGraph;
pub use id::{EdgeId, NodeId};
pub use missing_premise::{MissingPremise, RiskLevel, VerificationMode};
pub use scheme::{SchemeKind, SchemeNode};
pub use source::SourceSpan;
pub use validation::GraphValidationError;

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str =
        "Bootstrap nodes are only needed for onboarding. A small bootstrap layer is sufficient.";

    fn stated(id: &str, role: AtomRole, text: &str, start: usize, end: usize) -> AtomNode {
        AtomNode::new(NodeId::new(id), role, PropositionOrigin::Stated, text)
            .with_source_span(SourceSpan::new(start, end))
    }

    fn support_graph() -> ArgumentGraph {
        let premise_id = NodeId::new("premise-1");
        let scheme_id = NodeId::new("support-1");
        let claim_id = NodeId::new("claim-1");

        let mut graph = ArgumentGraph::new();
        graph.add_atom(stated(
            "premise-1",
            AtomRole::Premise,
            "Bootstrap nodes are only needed for onboarding.",
            0,
            47,
        ));
        graph.add_scheme(SchemeNode::new(scheme_id.clone(), SchemeKind::Support));
        graph.add_atom(stated(
            "claim-1",
            AtomRole::Claim,
            "A small bootstrap layer is sufficient.",
            48,
            SOURCE.len(),
        ));
        graph.add_edge(Edge::new(
            EdgeId::new("edge-1"),
            premise_id,
            scheme_id.clone(),
        ));
        graph.add_edge(Edge::new(
            EdgeId::new("edge-2"),
            scheme_id,
            claim_id.clone(),
        ));
        graph.major_claim_id = Some(claim_id);
        graph
    }

    fn empty_cause_view(cause: CauseLens) -> CauseView {
        CauseView {
            cause,
            proposition_ids: Vec::new(),
            scheme_ids: Vec::new(),
            related_missing_proposition_ids: Vec::new(),
        }
    }

    fn document_views() -> Vec<DocumentView> {
        DocumentViewKind::all()
            .into_iter()
            .map(|kind| DocumentView {
                kind,
                cause_sources: CauseLens::all().to_vec(),
            })
            .collect()
    }

    #[test]
    fn validates_atom_scheme_atom_support_graph() {
        assert_eq!(support_graph().validate_against_source(SOURCE), Ok(()));
    }

    #[test]
    fn rejects_direct_atom_to_atom_edge() {
        let premise_id = NodeId::new("premise-1");
        let claim_id = NodeId::new("claim-1");

        let mut graph = ArgumentGraph::new();
        graph.add_atom(stated("premise-1", AtomRole::Premise, "Premise", 0, 9));
        graph.add_atom(stated("claim-1", AtomRole::Claim, "Claim", 10, 15));
        graph.add_edge(Edge::new(EdgeId::new("edge-1"), premise_id, claim_id));

        assert!(matches!(
            graph.validate(),
            Err(GraphValidationError::DirectAtomToAtomEdge(_))
        ));
    }

    #[test]
    fn rejects_unknown_edge_target() {
        let premise_id = NodeId::new("premise-1");
        let mut graph = ArgumentGraph::new();
        graph.add_atom(stated("premise-1", AtomRole::Premise, "Premise", 0, 9));
        graph.add_edge(Edge::new(
            EdgeId::new("edge-1"),
            premise_id,
            NodeId::new("missing-scheme"),
        ));

        assert!(matches!(
            graph.validate(),
            Err(GraphValidationError::UnknownEdgeTarget { .. })
        ));
    }

    #[test]
    fn finds_assumptions_attached_to_scheme() {
        let premise_id = NodeId::new("premise-1");
        let assumption_id = NodeId::new("assumption-1");
        let scheme_id = NodeId::new("support-1");
        let claim_id = NodeId::new("claim-1");

        let mut graph = ArgumentGraph::new();
        graph.add_atom(stated("premise-1", AtomRole::Premise, "Premise", 0, 9));
        graph.add_atom(AtomNode::new(
            assumption_id.clone(),
            AtomRole::Assumption,
            PropositionOrigin::Missing,
            "Peers can reconnect without ongoing bootstrap availability.",
        ));
        graph.add_scheme(SchemeNode::new(scheme_id.clone(), SchemeKind::Support));
        graph.add_atom(stated("claim-1", AtomRole::Claim, "Claim", 10, 15));
        graph.add_edge(Edge::new(
            EdgeId::new("edge-1"),
            premise_id,
            scheme_id.clone(),
        ));
        graph.add_edge(Edge::new(
            EdgeId::new("edge-2"),
            assumption_id.clone(),
            scheme_id.clone(),
        ));
        graph.add_edge(Edge::new(
            EdgeId::new("edge-3"),
            scheme_id.clone(),
            claim_id,
        ));

        let assumptions = graph.assumption_atoms_for_scheme(&scheme_id);
        assert_eq!(assumptions.len(), 1);
        assert_eq!(assumptions[0].id, assumption_id);
    }

    #[test]
    fn rejects_stated_proposition_without_source() {
        let mut graph = ArgumentGraph::new();
        graph.add_atom(AtomNode::new(
            NodeId::new("claim-1"),
            AtomRole::Claim,
            PropositionOrigin::Stated,
            "Claim",
        ));

        assert!(matches!(
            graph.validate(),
            Err(GraphValidationError::StatedAtomHasNoSourceSpan(_))
        ));
    }

    #[test]
    fn rejects_source_span_outside_document() {
        let mut graph = support_graph();
        graph
            .atom(&NodeId::new("claim-1"))
            .expect("claim should exist");
        let Node::Atom(claim) = graph
            .nodes
            .iter_mut()
            .find(|node| node.id().as_str() == "claim-1")
            .expect("claim should exist")
        else {
            panic!("claim should be an atom");
        };
        claim.source_spans[0].end += 1;

        assert!(matches!(
            graph.validate_against_source(SOURCE),
            Err(GraphValidationError::SourceSpanOutOfBounds { .. })
        ));
    }

    #[test]
    fn validates_canonical_document_analysis() {
        let mut graph = support_graph();
        let proposition_id = NodeId::new("missing-1");
        let scheme_id = NodeId::new("support-1");
        graph.add_atom(AtomNode::new(
            proposition_id.clone(),
            AtomRole::Assumption,
            PropositionOrigin::Missing,
            "Peers can reconnect without the bootstrap layer.",
        ));
        graph.add_edge(Edge::new(
            EdgeId::new("edge-3"),
            proposition_id.clone(),
            scheme_id.clone(),
        ));
        let analysis = DocumentArgumentAnalysis {
            graph,
            inferences: vec![ArgumentInference {
                scheme_id: scheme_id.clone(),
                premise_ids: vec![NodeId::new("premise-1")],
                conclusion_id: NodeId::new("claim-1"),
                missing_premises: vec![MissingPremise {
                    proposition_id: proposition_id.clone(),
                    why_needed: "The conclusion depends on reconnection succeeding.".into(),
                    risk: RiskLevel::High,
                    verification_mode: VerificationMode::BuildTest,
                }],
            }],
            document_views: document_views(),
            argument_findings: Vec::new(),
            cause_views: CauseLens::all()
                .into_iter()
                .map(|cause| {
                    let mut view = empty_cause_view(cause);
                    if cause == CauseLens::How {
                        view.proposition_ids = vec![proposition_id.clone()];
                        view.scheme_ids = vec![scheme_id.clone()];
                    }
                    view
                })
                .collect(),
        };

        assert_eq!(analysis.validate(SOURCE), Ok(()));
    }

    #[test]
    fn permits_one_inference_in_multiple_cause_views() {
        let mut analysis = {
            let mut graph = support_graph();
            let proposition_id = NodeId::new("missing-1");
            graph.add_atom(AtomNode::new(
                proposition_id.clone(),
                AtomRole::Assumption,
                PropositionOrigin::Missing,
                "Peers can reconnect without the bootstrap layer.",
            ));
            graph.add_edge(Edge::new(
                EdgeId::new("edge-3"),
                proposition_id.clone(),
                NodeId::new("support-1"),
            ));
            DocumentArgumentAnalysis {
                graph,
                inferences: vec![ArgumentInference {
                    scheme_id: NodeId::new("support-1"),
                    premise_ids: vec![NodeId::new("premise-1")],
                    conclusion_id: NodeId::new("claim-1"),
                    missing_premises: vec![MissingPremise {
                        proposition_id,
                        why_needed: "Reconnection must still work.".into(),
                        risk: RiskLevel::High,
                        verification_mode: VerificationMode::BuildTest,
                    }],
                }],
                document_views: document_views(),
                argument_findings: Vec::new(),
                cause_views: CauseLens::all().into_iter().map(empty_cause_view).collect(),
            }
        };
        analysis.cause_views[0].scheme_ids = vec![NodeId::new("support-1")];
        analysis.cause_views[3].scheme_ids = vec![NodeId::new("support-1")];

        assert_eq!(analysis.validate(SOURCE), Ok(()));
    }

    #[test]
    fn rejects_invalid_cause_grounding_references() {
        let mut analysis = DocumentArgumentAnalysis {
            graph: ArgumentGraph::new(),
            inferences: Vec::new(),
            document_views: document_views(),
            argument_findings: Vec::new(),
            cause_views: CauseLens::all().into_iter().map(empty_cause_view).collect(),
        };
        analysis.cause_views[0].proposition_ids = vec![NodeId::new("unknown")];
        assert!(matches!(
            analysis.validate("A draft."),
            Err(AnalysisValidationError::InvalidCauseProposition { .. })
        ));
    }

    #[test]
    fn validates_cause_and_related_missing_premise() {
        let mut graph = support_graph();
        let missing_id = NodeId::new("missing-1");
        let scheme_id = NodeId::new("support-1");
        graph.add_atom(AtomNode::new(
            missing_id.clone(),
            AtomRole::Assumption,
            PropositionOrigin::Missing,
            "Peers can reconnect without the bootstrap layer.",
        ));
        graph.add_edge(Edge::new(
            EdgeId::new("edge-3"),
            missing_id.clone(),
            scheme_id.clone(),
        ));
        let mut views = CauseLens::all()
            .into_iter()
            .map(empty_cause_view)
            .collect::<Vec<_>>();
        views[3].proposition_ids = vec![NodeId::new("claim-1"), missing_id.clone()];
        views[3].scheme_ids = vec![scheme_id.clone()];
        views[3].related_missing_proposition_ids = vec![missing_id.clone()];
        let analysis = DocumentArgumentAnalysis {
            graph,
            inferences: vec![ArgumentInference {
                scheme_id,
                premise_ids: vec![NodeId::new("premise-1")],
                conclusion_id: NodeId::new("claim-1"),
                missing_premises: vec![MissingPremise {
                    proposition_id: missing_id,
                    why_needed: "The mechanism needs this connection.".into(),
                    risk: RiskLevel::High,
                    verification_mode: VerificationMode::ReasoningOnly,
                }],
            }],
            document_views: document_views(),
            argument_findings: Vec::new(),
            cause_views: views,
        };

        assert_eq!(analysis.validate(SOURCE), Ok(()));
    }

    #[test]
    fn unsupported_premise_is_valid_but_supported_conclusion_is_not() {
        let mut analysis = DocumentArgumentAnalysis {
            graph: support_graph(),
            inferences: vec![ArgumentInference {
                scheme_id: NodeId::new("support-1"),
                premise_ids: vec![NodeId::new("premise-1")],
                conclusion_id: NodeId::new("claim-1"),
                missing_premises: Vec::new(),
            }],
            document_views: document_views(),
            argument_findings: vec![ArgumentFinding {
                kind: ArgumentFeedbackKind::UnsupportedClaim,
                opening: "The assertion has no supporting reason in the text.".into(),
                risk: RiskLevel::Medium,
                anchor_proposition_id: NodeId::new("premise-1"),
                proposition_ids: vec![NodeId::new("premise-1")],
                scheme_ids: Vec::new(),
                verification_mode: Some(VerificationMode::ReasoningOnly),
            }],
            cause_views: CauseLens::all().into_iter().map(empty_cause_view).collect(),
        };
        assert_eq!(analysis.validate(SOURCE), Ok(()));

        analysis.argument_findings[0].anchor_proposition_id = NodeId::new("claim-1");
        analysis.argument_findings[0].proposition_ids = vec![NodeId::new("claim-1")];
        let error = analysis.validate(SOURCE).unwrap_err();
        assert!(
            matches!(&error, AnalysisValidationError::InvalidUnsupportedClaim { proposition_id, .. }
            if proposition_id.as_str() == "claim-1")
        );
        assert!(error.to_string().contains("modeled support support-1"));

        let mut invalid_anchor = analysis.argument_findings[0].clone();
        invalid_anchor.anchor_proposition_id = NodeId::new("unknown");
        let mut valid = analysis.argument_findings[0].clone();
        valid.anchor_proposition_id = NodeId::new("premise-1");
        valid.proposition_ids = vec![NodeId::new("premise-1")];
        analysis
            .argument_findings
            .extend([invalid_anchor, valid.clone(), valid]);
        let errors = argument_finding_errors(
            &analysis.graph,
            &analysis.inferences,
            SOURCE,
            &analysis.argument_findings,
        );
        assert_eq!(errors.len(), 3);
        assert!(matches!(
            errors[0],
            AnalysisValidationError::InvalidUnsupportedClaim { .. }
        ));
        assert!(matches!(
            errors[1],
            AnalysisValidationError::InvalidArgumentAnchor { .. }
        ));
        assert!(matches!(
            errors[2],
            AnalysisValidationError::DuplicateArgumentFinding(
                ArgumentFeedbackKind::UnsupportedClaim
            )
        ));
    }

    #[test]
    fn validates_added_argument_finding_categories() {
        let proposition_ids = vec![NodeId::new("premise-1"), NodeId::new("claim-1")];
        let findings = [
            ArgumentFeedbackKind::MeaningShift,
            ArgumentFeedbackKind::IrrelevantSupport,
            ArgumentFeedbackKind::RestrictedAlternatives,
        ]
        .into_iter()
        .map(|kind| ArgumentFinding {
            kind,
            opening: "The inference depends on a specific unresolved relationship.".into(),
            risk: RiskLevel::Medium,
            anchor_proposition_id: NodeId::new("claim-1"),
            proposition_ids: proposition_ids.clone(),
            scheme_ids: vec![NodeId::new("support-1")],
            verification_mode: Some(VerificationMode::ReasoningOnly),
        })
        .collect();
        let analysis = DocumentArgumentAnalysis {
            graph: support_graph(),
            inferences: vec![ArgumentInference {
                scheme_id: NodeId::new("support-1"),
                premise_ids: vec![NodeId::new("premise-1")],
                conclusion_id: NodeId::new("claim-1"),
                missing_premises: Vec::new(),
            }],
            document_views: document_views(),
            argument_findings: findings,
            cause_views: CauseLens::all().into_iter().map(empty_cause_view).collect(),
        };

        assert_eq!(analysis.validate(SOURCE), Ok(()));
    }
}
