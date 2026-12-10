use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CauseLens {
    Why,
    What,
    Needs,
    How,
}

impl CauseLens {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Why => "why",
            Self::What => "what",
            Self::Needs => "needs",
            Self::How => "how",
        }
    }

    pub fn heading(self) -> &'static str {
        match self {
            Self::Why => "Why it exists",
            Self::What => "What it is",
            Self::Needs => "What it needs",
            Self::How => "How it works",
        }
    }

    pub fn all() -> [Self; 4] {
        [Self::Why, Self::What, Self::Needs, Self::How]
    }
}

impl Display for CauseLens {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for CauseLens {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "why" => Ok(Self::Why),
            "what" => Ok(Self::What),
            "needs" => Ok(Self::Needs),
            "how" => Ok(Self::How),
            other => Err(format!("Unknown cause lens: {other}")),
        }
    }
}
