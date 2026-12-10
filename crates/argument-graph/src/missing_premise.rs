use crate::NodeId;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskLevel {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationMode {
    WebCheckable,
    BuildTest,
    ReasoningOnly,
}

impl VerificationMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WebCheckable => "web_checkable",
            Self::BuildTest => "build_test",
            Self::ReasoningOnly => "reasoning_only",
        }
    }
}

impl Display for VerificationMode {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for VerificationMode {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "web_checkable" => Ok(Self::WebCheckable),
            "build_test" => Ok(Self::BuildTest),
            "reasoning_only" => Ok(Self::ReasoningOnly),
            other => Err(format!("Unknown verification mode: {other}")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MissingPremise {
    pub proposition_id: NodeId,
    pub why_needed: String,
    pub risk: RiskLevel,
    pub verification_mode: VerificationMode,
}
