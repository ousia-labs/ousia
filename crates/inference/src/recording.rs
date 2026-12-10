use codex_app_server_protocol::{ServerNotification, ThreadItem, ThreadItemPayload, Turn};
use serde_json::{json, Value};

use crate::EventRecorder;

pub(super) struct CodexTurnRecorder {
    recording: EventRecorder,
}

impl CodexTurnRecorder {
    pub(super) fn new(recording: EventRecorder) -> Self {
        Self { recording }
    }

    pub(super) fn event(&self, method: &str, payload: Value) {
        (self.recording)(method, payload);
    }

    pub(super) fn notification(&self, notification: &ServerNotification, thread: &str, turn: &str) {
        use ServerNotification as N;
        // Only typed analysis-turn notifications are eligible. Never serialize the whole event bus.
        macro_rules! capture {
            ($value:ident, $method:literal) => {
                if $value.thread_id == thread && $value.turn_id == turn {
                    self.event($method, json!($value));
                }
            };
        }
        match notification {
            N::AgentMessageDelta(n) => capture!(n, "item/agentMessage/delta"),
            N::ReasoningSummaryTextDelta(n) => capture!(n, "item/reasoning/summaryTextDelta"),
            N::ReasoningSummaryPartAdded(n) => capture!(n, "item/reasoning/summaryPartAdded"),
            N::ThreadTokenUsageUpdated(n) => capture!(n, "thread/tokenUsage/updated"),
            N::Error(n) if n.thread_id == thread && n.turn_id == turn => {
                self.event("error", diagnostic_metadata(json!(n)));
            }
            N::ModelRerouted(n) => capture!(n, "model/rerouted"),
            N::ModelSafetyBufferingUpdated(n) => capture!(n, "model/safetyBuffering/updated"),
            N::TurnModerationMetadata(n) if n.thread_id == thread && n.turn_id == turn => {
                self.event(
                    "turn/moderationMetadata",
                    json!({
                        "threadId": thread, "turnId": turn,
                        "metadata": diagnostic_metadata(n.metadata.clone()),
                    }),
                );
            }
            N::RawResponseCompleted(n) if n.thread_id == thread && n.turn_id == turn => {
                self.event(
                    "rawResponse/completed",
                    json!({
                        "threadId": thread, "turnId": turn, "responseId": n.response_id,
                        "usage": n.usage,
                    }),
                );
            }
            N::TurnStarted(n) if n.thread_id == thread && n.turn.id == turn => {
                self.event(
                    "turn/started",
                    json!({"threadId": thread, "turn": turn_details(&n.turn)}),
                );
            }
            N::TurnCompleted(n) if n.thread_id == thread && n.turn.id == turn => {
                self.event(
                    "turn/completed",
                    json!({"threadId": thread, "turn": turn_details(&n.turn)}),
                );
            }
            N::ItemStarted(n) if n.thread_id == thread && n.turn_id == turn => {
                if let Some(item) = item_details(&n.item) {
                    self.event("item/started", json!({
                        "threadId": thread, "turnId": turn, "item": item, "startedAtMs": n.started_at_ms,
                    }));
                }
            }
            N::ItemCompleted(n) if n.thread_id == thread && n.turn_id == turn => {
                if let Some(item) = item_details(&n.item) {
                    self.event("item/completed", json!({
                        "threadId": thread, "turnId": turn, "item": item, "completedAtMs": n.completed_at_ms,
                    }));
                }
            }
            _ => {}
        }
    }
}

pub(super) fn turn_details(turn: &Turn) -> Value {
    json!({
        "id": turn.id, "status": turn.status, "error": turn.error,
        "startedAt": turn.started_at, "completedAt": turn.completed_at,
        "durationMs": turn.duration_ms, "itemsView": turn.items_view,
        "items": turn.items.iter().filter_map(item_details).collect::<Vec<_>>(),
    })
}

fn item_details(item: &ThreadItem) -> Option<Value> {
    match &item.payload {
        ThreadItemPayload::AgentMessage {
            id, text, phase, ..
        } => Some(json!({
            "type": "agentMessage", "id": id, "text": text, "phase": phase,
        })),
        ThreadItemPayload::Reasoning { id, summary, .. } => Some(json!({
            "type": "reasoning", "id": id, "summary": summary,
        })),
        _ => None,
    }
}

fn diagnostic_metadata(mut value: Value) -> Value {
    match &mut value {
        Value::Object(fields) => {
            fields.retain(|key, _| {
                !matches!(
                    key.to_ascii_lowercase().replace(['_', '-'], "").as_str(),
                    "authorization"
                        | "apikey"
                        | "accesstoken"
                        | "refreshtoken"
                        | "idtoken"
                        | "cookie"
                        | "cookies"
                        | "headers"
                        | "requestheaders"
                        | "credentials"
                        | "encryptedcontent"
                        | "rawreasoning"
                        | "reasoningcontent"
                )
            });
            for field in fields.values_mut() {
                *field = diagnostic_metadata(std::mem::take(field));
            }
        }
        Value::Array(values) => {
            for value in values {
                *value = diagnostic_metadata(std::mem::take(value));
            }
        }
        _ => {}
    }
    value
}

#[cfg(test)]
mod tests {
    use super::diagnostic_metadata;
    use serde_json::json;

    #[test]
    fn keeps_upstream_error_metadata_and_redacts_nested_secrets() {
        assert_eq!(
            diagnostic_metadata(json!({
                "message": "Incomplete response: max_output_tokens", "willRetry": false,
                "nested": [{"requestId": "req_123", "access_token": "secret", "headers": {"Cookie": "secret"}}],
                "encrypted_content": "private"
            })),
            json!({
                "message": "Incomplete response: max_output_tokens", "willRetry": false,
                "nested": [{"requestId": "req_123"}]
            })
        );
    }
}
