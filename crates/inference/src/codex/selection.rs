use anyhow::{anyhow, ensure, Result};
use serde::{Deserialize, Serialize};

use super::OpenAiModelOption;

/// A concrete pair. An absent preference is different from an incomplete saved pair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OpenAiSelection {
    pub model: String,
    pub reasoning_effort: String,
}

impl OpenAiSelection {
    pub fn incompatible() -> Self {
        Self {
            model: "[incompatible saved selection]".into(),
            reasoning_effort: String::new(),
        }
    }

    pub fn decode_saved(value: Option<serde_json::Value>) -> Option<Self> {
        value
            .filter(|value| !value.is_null())
            .map(|value| serde_json::from_value(value).unwrap_or_else(|_| Self::incompatible()))
    }

    pub fn validate(&self, models: &[OpenAiModelOption]) -> Result<()> {
        ensure!(self != &Self::incompatible(), "Saved OpenAI settings use an unsupported format. Choose a model and explicit reasoning depth in Settings.");
        let model = models.iter().find(|model| model.id == self.model)
            .ok_or_else(|| anyhow!("The saved OpenAI model is unavailable. Choose a model and reasoning depth in Settings."))?;
        ensure!(
            model
                .supported_reasoning_efforts
                .iter()
                .any(|effort| effort.id == self.reasoning_effort),
            "Choose an explicit reasoning depth supported by this OpenAI model in Settings."
        );
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectionStatus {
    Ready,
    NeedsSelection,
    Unavailable,
    Error,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenAiModelChoice {
    #[serde(flatten)]
    pub model: OpenAiModelOption,
    /// Retain the current depth on a model change only when Codex supports it.
    pub reasoning_effort_on_select: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenAiCatalog {
    pub models: Vec<OpenAiModelChoice>,
    pub selection: Option<OpenAiSelection>,
    pub status: SelectionStatus,
    pub error: Option<String>,
    /// model/list is a Codex snapshot, not evidence of a successful network refresh.
    pub freshness: &'static str,
}

impl OpenAiCatalog {
    pub fn new(models: Vec<OpenAiModelOption>, saved: Option<OpenAiSelection>) -> Self {
        let selection = saved.or_else(|| {
            models
                .iter()
                .find(|m| m.is_default)
                .map(|model| OpenAiSelection {
                    model: model.id.clone(),
                    reasoning_effort: model.default_reasoning_effort.clone(),
                })
        });
        let error = selection.as_ref().map_or_else(
            || {
                Some(
                    "No recommended OpenAI model is available. Choose a model and reasoning depth."
                        .into(),
                )
            },
            |selection| selection.validate(&models).err().map(|e| e.to_string()),
        );
        let status = if models.is_empty() {
            SelectionStatus::Unavailable
        } else if error.is_some() {
            SelectionStatus::NeedsSelection
        } else {
            SelectionStatus::Ready
        };
        let models = models
            .into_iter()
            .map(|model| {
                let reasoning_effort_on_select = selection.as_ref().and_then(|selection| {
                    model
                        .supported_reasoning_efforts
                        .iter()
                        .any(|e| e.id == selection.reasoning_effort)
                        .then(|| selection.reasoning_effort.clone())
                });
                OpenAiModelChoice {
                    model,
                    reasoning_effort_on_select,
                }
            })
            .collect();
        Self {
            models,
            selection,
            status,
            error,
            freshness: "codex_managed_snapshot",
        }
    }

    pub fn failed(saved: Option<OpenAiSelection>, error: String) -> Self {
        Self {
            models: Vec::new(),
            selection: saved,
            status: SelectionStatus::Error,
            error: Some(error),
            freshness: "unknown",
        }
    }
}

#[cfg(test)]
mod tests;
