use crate::atom::{AtomNode, AtomRole, Node, PropositionOrigin};
use crate::edge::Edge;
use crate::id::NodeId;
use crate::scheme::SchemeNode;
use crate::validation::GraphValidationError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArgumentGraph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub major_claim_id: Option<NodeId>,
}

impl ArgumentGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_atom(&mut self, atom: AtomNode) {
        self.nodes.push(Node::Atom(atom));
    }

    pub fn add_scheme(&mut self, scheme: SchemeNode) {
        self.nodes.push(Node::Scheme(scheme));
    }

    pub fn add_edge(&mut self, edge: Edge) {
        self.edges.push(edge);
    }

    pub fn node(&self, id: &NodeId) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id() == id)
    }

    pub fn atom(&self, id: &NodeId) -> Option<&AtomNode> {
        self.node(id).and_then(Node::as_atom)
    }

    pub fn atom_mut(&mut self, id: &NodeId) -> Option<&mut AtomNode> {
        self.nodes.iter_mut().find_map(|node| match node {
            Node::Atom(atom) if &atom.id == id => Some(atom),
            _ => None,
        })
    }

    pub fn scheme(&self, id: &NodeId) -> Option<&SchemeNode> {
        self.node(id).and_then(Node::as_scheme)
    }

    pub fn incoming_edges(&self, id: &NodeId) -> Vec<&Edge> {
        self.edges.iter().filter(|edge| &edge.to == id).collect()
    }

    pub fn outgoing_edges(&self, id: &NodeId) -> Vec<&Edge> {
        self.edges.iter().filter(|edge| &edge.from == id).collect()
    }

    pub fn schemes_between(&self, from_atom: &NodeId, to_node: &NodeId) -> Vec<&SchemeNode> {
        self.outgoing_edges(from_atom)
            .into_iter()
            .filter_map(|edge| self.scheme(&edge.to))
            .filter(|scheme| {
                self.outgoing_edges(&scheme.id)
                    .into_iter()
                    .any(|edge| &edge.to == to_node)
            })
            .collect()
    }

    pub fn assumption_atoms_for_scheme(&self, scheme_id: &NodeId) -> Vec<&AtomNode> {
        self.incoming_edges(scheme_id)
            .into_iter()
            .filter_map(|edge| self.atom(&edge.from))
            .filter(|atom| atom.role == AtomRole::Assumption)
            .collect()
    }

    pub fn has_edge(&self, from: &NodeId, to: &NodeId) -> bool {
        self.edges
            .iter()
            .any(|edge| &edge.from == from && &edge.to == to)
    }

    pub fn validate(&self) -> Result<(), GraphValidationError> {
        let mut nodes_by_id = HashMap::new();
        for node in &self.nodes {
            let id = node.id();
            if id.as_str().trim().is_empty() {
                return Err(GraphValidationError::EmptyNodeId);
            }
            if nodes_by_id.insert(id.clone(), node).is_some() {
                return Err(GraphValidationError::DuplicateNodeId(id.clone()));
            }

            let Node::Atom(atom) = node else {
                continue;
            };
            if atom.text.trim().is_empty() {
                return Err(GraphValidationError::EmptyAtomText(id.clone()));
            }
            if atom.origin == PropositionOrigin::Stated && atom.source_spans.is_empty() {
                return Err(GraphValidationError::StatedAtomHasNoSourceSpan(id.clone()));
            }
            if atom.origin != PropositionOrigin::Stated && !atom.source_spans.is_empty() {
                return Err(GraphValidationError::NonStatedAtomHasSourceSpan(id.clone()));
            }
            if (atom.role == AtomRole::Assumption) != (atom.origin == PropositionOrigin::Missing) {
                return Err(GraphValidationError::AssumptionOriginMismatch(id.clone()));
            }
            for span in &atom.source_spans {
                if span.start >= span.end {
                    return Err(GraphValidationError::InvalidSourceSpan {
                        node_id: id.clone(),
                        start: span.start,
                        end: span.end,
                    });
                }
            }
        }

        if let Some(major_claim_id) = &self.major_claim_id {
            match nodes_by_id.get(major_claim_id) {
                Some(Node::Atom(atom)) if atom.role == AtomRole::Claim => {}
                Some(Node::Atom(_)) => {
                    return Err(GraphValidationError::MajorClaimIsNotClaimAtom(
                        major_claim_id.clone(),
                    ));
                }
                Some(Node::Scheme(_)) => {
                    return Err(GraphValidationError::MajorClaimIsNotAtom(
                        major_claim_id.clone(),
                    ));
                }
                None => {
                    return Err(GraphValidationError::UnknownMajorClaimId(
                        major_claim_id.clone(),
                    ));
                }
            }
        }

        let mut edge_ids = std::collections::HashSet::new();
        for edge in &self.edges {
            if edge.id.as_str().trim().is_empty() {
                return Err(GraphValidationError::EmptyEdgeId);
            }
            if !edge_ids.insert(edge.id.clone()) {
                return Err(GraphValidationError::DuplicateEdgeId(edge.id.clone()));
            }

            if edge.from == edge.to {
                return Err(GraphValidationError::SelfEdge(edge.id.clone()));
            }

            let Some(source) = nodes_by_id.get(&edge.from) else {
                return Err(GraphValidationError::UnknownEdgeSource {
                    edge_id: edge.id.clone(),
                    node_id: edge.from.clone(),
                });
            };
            let Some(target) = nodes_by_id.get(&edge.to) else {
                return Err(GraphValidationError::UnknownEdgeTarget {
                    edge_id: edge.id.clone(),
                    node_id: edge.to.clone(),
                });
            };

            if matches!(source, Node::Atom(_)) && matches!(target, Node::Atom(_)) {
                return Err(GraphValidationError::DirectAtomToAtomEdge(edge.id.clone()));
            }
        }

        for node in &self.nodes {
            let Node::Scheme(scheme) = node else {
                continue;
            };
            if self.incoming_edges(&scheme.id).is_empty() {
                return Err(GraphValidationError::SchemeHasNoIncomingEdges(
                    scheme.id.clone(),
                ));
            }
            if self.outgoing_edges(&scheme.id).is_empty() {
                return Err(GraphValidationError::SchemeHasNoOutgoingEdges(
                    scheme.id.clone(),
                ));
            }
        }

        Ok(())
    }

    pub fn validate_against_source(&self, source: &str) -> Result<(), GraphValidationError> {
        self.validate()?;
        for node in &self.nodes {
            let Node::Atom(atom) = node else {
                continue;
            };
            for span in &atom.source_spans {
                if span.end > source.len()
                    || !source.is_char_boundary(span.start)
                    || !source.is_char_boundary(span.end)
                {
                    return Err(GraphValidationError::SourceSpanOutOfBounds {
                        node_id: atom.id.clone(),
                        start: span.start,
                        end: span.end,
                        source_len: source.len(),
                    });
                }
            }
        }
        Ok(())
    }
}
