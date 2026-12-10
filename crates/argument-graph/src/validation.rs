use crate::id::{EdgeId, NodeId};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphValidationError {
    EmptyNodeId,
    EmptyEdgeId,
    EmptyAtomText(NodeId),
    DuplicateNodeId(NodeId),
    DuplicateEdgeId(EdgeId),
    UnknownMajorClaimId(NodeId),
    MajorClaimIsNotAtom(NodeId),
    MajorClaimIsNotClaimAtom(NodeId),
    UnknownEdgeSource {
        edge_id: EdgeId,
        node_id: NodeId,
    },
    UnknownEdgeTarget {
        edge_id: EdgeId,
        node_id: NodeId,
    },
    DirectAtomToAtomEdge(EdgeId),
    SelfEdge(EdgeId),
    StatedAtomHasNoSourceSpan(NodeId),
    NonStatedAtomHasSourceSpan(NodeId),
    AssumptionOriginMismatch(NodeId),
    InvalidSourceSpan {
        node_id: NodeId,
        start: usize,
        end: usize,
    },
    SourceSpanOutOfBounds {
        node_id: NodeId,
        start: usize,
        end: usize,
        source_len: usize,
    },
    SchemeHasNoIncomingEdges(NodeId),
    SchemeHasNoOutgoingEdges(NodeId),
}

impl fmt::Display for GraphValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyNodeId => f.write_str("argument node id cannot be empty"),
            Self::EmptyEdgeId => f.write_str("argument edge id cannot be empty"),
            Self::EmptyAtomText(id) => write!(f, "argument atom {id} has empty text"),
            Self::DuplicateNodeId(id) => write!(f, "duplicate argument node id: {id}"),
            Self::DuplicateEdgeId(id) => write!(f, "duplicate argument edge id: {id}"),
            Self::UnknownMajorClaimId(id) => write!(f, "unknown major claim id: {id}"),
            Self::MajorClaimIsNotAtom(id) => {
                write!(f, "major claim id points to a scheme node: {id}")
            }
            Self::MajorClaimIsNotClaimAtom(id) => {
                write!(f, "major claim id points to a non-claim atom: {id}")
            }
            Self::UnknownEdgeSource { edge_id, node_id } => {
                write!(f, "edge {edge_id} references unknown source node {node_id}")
            }
            Self::UnknownEdgeTarget { edge_id, node_id } => {
                write!(f, "edge {edge_id} references unknown target node {node_id}")
            }
            Self::DirectAtomToAtomEdge(id) => {
                write!(f, "edge {id} connects two atom nodes directly")
            }
            Self::SelfEdge(id) => write!(f, "edge {id} points to its source node"),
            Self::StatedAtomHasNoSourceSpan(id) => {
                write!(f, "stated proposition {id} has no source span")
            }
            Self::NonStatedAtomHasSourceSpan(id) => {
                write!(f, "non-stated proposition {id} has a source span")
            }
            Self::AssumptionOriginMismatch(id) => {
                write!(f, "proposition {id} has inconsistent assumption role and origin")
            }
            Self::InvalidSourceSpan {
                node_id,
                start,
                end,
            } => write!(f, "proposition {node_id} has invalid source span {start}..{end}"),
            Self::SourceSpanOutOfBounds {
                node_id,
                start,
                end,
                source_len,
            } => write!(
                f,
                "proposition {node_id} source span {start}..{end} is outside source length {source_len}"
            ),
            Self::SchemeHasNoIncomingEdges(id) => {
                write!(f, "scheme node {id} has no incoming edges")
            }
            Self::SchemeHasNoOutgoingEdges(id) => {
                write!(f, "scheme node {id} has no outgoing edges")
            }
        }
    }
}

impl std::error::Error for GraphValidationError {}
