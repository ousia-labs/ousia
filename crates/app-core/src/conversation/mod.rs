//! One ordered model conversation per document analysis, independent of UI focus.
use anyhow::{bail, ensure, Result};
use ousia_inference::TurnMessage;
use serde::{Deserialize, Serialize};

pub mod context;
mod lease;
pub use context::{AnalysisCheckpoint, PreparedTurn};
pub use lease::TurnLease;
#[cfg(test)]
mod context_tests;
#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Focus {
    pub id: String,
    pub kind: String,
    pub key: String,
}

impl Focus {
    pub fn guided(id: &str) -> Self {
        Self {
            id: id.into(),
            kind: "guided".into(),
            key: "guided".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub focus: Focus,
    pub role: String,
    /// Exact model-visible text, including the captured state for user turns.
    pub content: String,
}

impl Message {
    pub fn turn(&self) -> TurnMessage {
        if self.role == "user" {
            TurnMessage::user(&self.content)
        } else {
            TurnMessage::assistant(&self.content)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadBinding {
    pub snapshot_id: String,
    pub thread_id: String,
    pub last_message_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cycle {
    pub document_id: String,
    pub snapshot_id: String,
    pub messages: Vec<Message>,
    pub binding: Option<ThreadBinding>,
}

impl Cycle {
    pub fn new(document_id: &str, snapshot_id: &str) -> Self {
        Self {
            document_id: document_id.into(),
            snapshot_id: snapshot_id.into(),
            messages: vec![],
            binding: None,
        }
    }

    pub fn begin(&mut self, snapshot_id: &str) {
        if self.snapshot_id != snapshot_id {
            self.snapshot_id = snapshot_id.into();
            self.messages.clear();
            // Keep the retired binding until the new thread is committed.
        }
    }

    pub fn opening(&mut self, focus: Focus, id: &str, text: &str) -> Result<()> {
        ensure!(
            !text.trim().is_empty(),
            "A conversation opening cannot be empty."
        );
        if self.messages.iter().any(|m| m.id == id) {
            return Ok(());
        }
        self.messages.push(Message {
            id: id.into(),
            focus: focus.clone(),
            role: "assistant".into(),
            content: serde_json::json!({
                "focus":focus,"snapshotId":self.snapshot_id,"message":text
            })
            .to_string(),
        });
        Ok(())
    }

    pub fn cursor(&self) -> Option<usize> {
        let binding = self.binding.as_ref()?;
        if binding.snapshot_id != self.snapshot_id {
            return None;
        }
        self.messages
            .iter()
            .position(|m| m.id == binding.last_message_id)
            .map(|i| i + 1)
    }

    /// Apply under the host publication transaction with freshly loaded cycle state.
    pub fn commit(
        &mut self,
        prepared: &PreparedTurn,
        reply_id: &str,
        reply: &str,
        provider_thread_id: Option<&str>,
        repaired: bool,
    ) -> Result<bool> {
        ensure!(
            self.document_id == prepared.document_id && self.snapshot_id == prepared.snapshot_id,
            "guided.analysisChanged"
        );
        if let Some(existing) = self
            .messages
            .iter()
            .find(|m| m.id == prepared.request.user_message_id)
        {
            ensure!(
                existing.focus == prepared.focus
                    && existing.content == prepared.request.user_message,
                "Conversation request ID was reused with different input."
            );
            return Ok(false);
        }
        ensure!(
            self.messages.len() == prepared.history_len,
            "The document conversation changed during generation."
        );
        if self.messages.iter().any(|m| m.id == reply_id) {
            bail!("Duplicate reply ID.");
        }
        self.messages.extend([
            Message {
                id: prepared.request.user_message_id.clone(),
                focus: prepared.focus.clone(),
                role: "user".into(),
                content: prepared.request.user_message.clone(),
            },
            Message {
                id: reply_id.into(),
                focus: prepared.focus.clone(),
                role: "assistant".into(),
                content: reply.into(),
            },
        ]);
        self.binding = if repaired {
            None
        } else {
            provider_thread_id.map(|id| ThreadBinding {
                snapshot_id: self.snapshot_id.clone(),
                thread_id: id.into(),
                last_message_id: reply_id.into(),
            })
        };
        Ok(true)
    }
}
