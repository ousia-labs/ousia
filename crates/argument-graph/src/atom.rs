use crate::id::NodeId;
use crate::scheme::SchemeNode;
use crate::source::SourceSpan;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AtomRole {
    Claim,
    Premise,
    Assumption,
    Question,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PropositionOrigin {
    Stated,
    Synthesized,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtomNode {
    pub id: NodeId,
    pub role: AtomRole,
    pub origin: PropositionOrigin,
    pub text: String,
    pub source_spans: Vec<SourceSpan>,
}

impl AtomNode {
    pub fn new(
        id: NodeId,
        role: AtomRole,
        origin: PropositionOrigin,
        text: impl Into<String>,
    ) -> Self {
        Self {
            id,
            role,
            origin,
            text: text.into(),
            source_spans: Vec::new(),
        }
    }

    pub fn with_source_span(mut self, span: SourceSpan) -> Self {
        self.source_spans.push(span);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Node {
    Atom(AtomNode),
    Scheme(SchemeNode),
}

impl Node {
    pub fn id(&self) -> &NodeId {
        match self {
            Self::Atom(atom) => &atom.id,
            Self::Scheme(scheme) => &scheme.id,
        }
    }

    pub fn as_atom(&self) -> Option<&AtomNode> {
        match self {
            Self::Atom(atom) => Some(atom),
            Self::Scheme(_) => None,
        }
    }

    pub fn as_scheme(&self) -> Option<&SchemeNode> {
        match self {
            Self::Atom(_) => None,
            Self::Scheme(scheme) => Some(scheme),
        }
    }
}
