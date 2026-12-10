use crate::id::NodeId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SchemeKind {
    Support,
    Attack,
    DependsOn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchemeNode {
    pub id: NodeId,
    pub kind: SchemeKind,
    pub label: Option<String>,
}

impl SchemeNode {
    pub fn new(id: NodeId, kind: SchemeKind) -> Self {
        Self {
            id,
            kind,
            label: None,
        }
    }
}
