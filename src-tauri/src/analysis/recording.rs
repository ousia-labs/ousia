use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{ensure, Result};
use serde::Serialize;
use serde_json::{json, Value};

use crate::inference::{AppLanguage, InferenceProvenance, TurnOutput, TurnRequest, TurnResponse};

pub(crate) const AVAILABLE: bool = cfg!(debug_assertions) && !cfg!(feature = "app-store");

#[derive(Clone, Default)]
pub(crate) struct AnalysisRecording {
    state: Arc<Mutex<RecordingState>>,
}

#[derive(Default)]
struct RecordingState {
    armed: bool,
    active_id: Option<String>,
    last_outcome: Option<String>,
    last_title: Option<String>,
    error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RecordingStatus {
    available: bool,
    armed: bool,
    recording: bool,
    has_reports: bool,
    last_outcome: Option<String>,
    last_title: Option<String>,
    error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RunMetadata {
    pub document_id: String,
    pub title: String,
    pub source: String,
    pub source_hash: String,
    pub provenance: InferenceProvenance,
    pub language: AppLanguage,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Trace {
    format_version: u32,
    run_id: String,
    app_version: &'static str,
    started_at: String,
    outcome: String,
    elapsed_ms: u128,
    stage: String,
    error: Option<String>,
    metadata: RunMetadata,
    events: Vec<Value>,
    turns: BTreeMap<usize, RecordedTurn>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct RecordedTurn {
    stage: String,
    started_ms: u128,
    outcome: String,
    duration_ms: Option<u128>,
    first_provider_event_ms: Option<u128>,
    first_output_ms: Option<u128>,
    last_provider_event_ms: Option<u128>,
    provider_event_count: usize,
    retry_notices: usize,
    token_usage: Option<Value>,
    messages: BTreeMap<String, RecordedMessage>,
    reasoning_summaries: BTreeMap<String, BTreeMap<i64, String>>,
}

#[derive(Default, Serialize)]
struct RecordedMessage {
    text: String,
    completed: bool,
}

struct RecordingInner {
    trace: Trace,
    directory: PathBuf,
    started: Instant,
    next_turn: usize,
    next_event: usize,
    journal: Option<File>,
    last_snapshot: Instant,
}

#[derive(Clone)]
pub(crate) struct RunRecording {
    inner: Arc<Mutex<RecordingInner>>,
    owner: AnalysisRecording,
}

pub(crate) struct RecordingGuard {
    pub recording: RunRecording,
    finished: bool,
}

impl AnalysisRecording {
    pub(crate) fn status(&self, root: &Path) -> RecordingStatus {
        let state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        RecordingStatus {
            available: AVAILABLE,
            armed: AVAILABLE && state.armed,
            recording: AVAILABLE && state.active_id.is_some(),
            has_reports: AVAILABLE && root.is_dir(),
            last_outcome: state.last_outcome.clone(),
            last_title: state.last_title.clone(),
            error: state.error.clone(),
        }
    }

    pub(crate) fn arm(&self, armed: bool) -> Result<()> {
        ensure!(
            AVAILABLE,
            "Analysis recording is unavailable in release builds."
        );
        let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        ensure!(
            state.active_id.is_none(),
            "An analysis recording is already running."
        );
        state.armed = armed;
        state.error = None;
        Ok(())
    }

    pub(crate) fn begin(&self, root: &Path, metadata: RunMetadata) -> Option<RecordingGuard> {
        if !AVAILABLE {
            return None;
        }
        let run_id = uuid::Uuid::new_v4().to_string();
        {
            let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
            let environment_enabled = std::env::var("OUSIA_ANALYSIS_DEBUG").is_ok_and(|v| v == "1");
            if state.active_id.is_some() || (!state.armed && !environment_enabled) {
                return None;
            }
            state.armed = false;
            state.active_id = Some(run_id.clone());
            state.last_title = Some(metadata.title.clone());
            state.last_outcome = None;
            state.error = None;
        }
        let recording = RunRecording {
            owner: self.clone(),
            inner: Arc::new(Mutex::new(RecordingInner {
                directory: root.join(&run_id),
                started: Instant::now(),
                next_turn: 0,
                next_event: 0,
                journal: None,
                last_snapshot: Instant::now(),
                trace: Trace {
                    format_version: 2,
                    run_id,
                    app_version: env!("CARGO_PKG_VERSION"),
                    started_at: chrono::Utc::now().to_rfc3339(),
                    outcome: "running".to_string(),
                    elapsed_ms: 0,
                    stage: "starting".to_string(),
                    error: None,
                    metadata,
                    events: Vec::new(),
                    turns: BTreeMap::new(),
                },
            })),
        };
        recording.event("started", json!({}));
        Some(RecordingGuard {
            recording,
            finished: false,
        })
    }
}

impl RunRecording {
    pub(crate) fn id(&self) -> String {
        self.inner
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .trace
            .run_id
            .clone()
    }

    pub(crate) fn stage(&self, stage: &str) {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        inner.trace.stage = stage.to_string();
        self.push(&mut inner, "stage", json!({}));
    }

    pub(crate) fn event(&self, kind: &str, details: Value) {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        self.push(&mut inner, kind, details);
    }

    pub(crate) fn request(
        &self,
        request: &TurnRequest,
        configured_reasoning: Option<String>,
    ) -> usize {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        inner.next_turn += 1;
        let turn = inner.next_turn;
        let stage = inner.trace.stage.clone();
        let started_ms = inner.started.elapsed().as_millis();
        inner.trace.turns.insert(
            turn,
            RecordedTurn {
                stage,
                started_ms,
                outcome: "running".into(),
                ..RecordedTurn::default()
            },
        );
        let output = match &request.output {
            TurnOutput::Text => json!({"type": "text"}),
            TurnOutput::JsonSchema { schema } => json!({"type": "json_schema", "schema": schema}),
        };
        self.push(
            &mut inner,
            "request",
            json!({
                "turn": turn,
                "instructions": request.instructions,
                "messages": request.messages,
                "requestedReasoningEffort": request.reasoning_effort,
                "configuredReasoningEffort": configured_reasoning,
                "requestedMaxOutputTokens": request.max_output_tokens,
                "sizes": {
                    "instructionsBytes": request.instructions.len(),
                    "messageBytes": request.messages.iter().map(|m| m.content.len()).sum::<usize>(),
                    "messageCount": request.messages.len(),
                    "outputContractBytes": serde_json::to_vec(&output).map(|v| v.len()).unwrap_or(0),
                },
                "output": output,
            }),
        );
        turn
    }

    pub(crate) fn response(&self, turn: usize, elapsed_ms: u128, result: &Result<TurnResponse>) {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(recorded) = inner.trace.turns.get_mut(&turn) {
            recorded.outcome = if result.is_ok() {
                "completed"
            } else {
                "failed"
            }
            .into();
            recorded.duration_ms = Some(elapsed_ms);
            if let Ok(response) = result {
                if recorded.messages.is_empty() {
                    recorded.messages.insert(
                        "application-response".into(),
                        RecordedMessage {
                            text: response.text.clone(),
                            completed: true,
                        },
                    );
                    recorded.first_output_ms.get_or_insert(elapsed_ms);
                }
            }
        }
        let details = match result {
            Ok(response) => json!({"turn": turn, "durationMs": elapsed_ms, "text": response.text}),
            Err(error) => {
                json!({"turn": turn, "durationMs": elapsed_ms, "error": format!("{error:#}")})
            }
        };
        self.push(&mut inner, "response", details);
    }

    pub(crate) fn provider_event(&self, turn: usize, method: &str, payload: Value) {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        let elapsed = inner.started.elapsed().as_millis();
        if let Some(recorded) = inner.trace.turns.get_mut(&turn) {
            let turn_elapsed = elapsed.saturating_sub(recorded.started_ms);
            if !method.ends_with("/request") && method != "thread/context" {
                recorded.provider_event_count += 1;
                recorded.first_provider_event_ms.get_or_insert(turn_elapsed);
                recorded.last_provider_event_ms = Some(turn_elapsed);
            }
            if method == "error" && payload["willRetry"] == true {
                recorded.retry_notices += 1;
            }
            if method == "thread/tokenUsage/updated" {
                recorded.token_usage = Some(payload["tokenUsage"].clone());
            }
            if method == "item/agentMessage/delta" {
                if let (Some(id), Some(delta)) =
                    (payload["itemId"].as_str(), payload["delta"].as_str())
                {
                    recorded.first_output_ms.get_or_insert(turn_elapsed);
                    recorded
                        .messages
                        .entry(id.into())
                        .or_default()
                        .text
                        .push_str(delta);
                }
            }
            if method == "item/reasoning/summaryTextDelta" {
                if let (Some(id), Some(index), Some(delta)) = (
                    payload["itemId"].as_str(),
                    payload["summaryIndex"].as_i64(),
                    payload["delta"].as_str(),
                ) {
                    recorded
                        .reasoning_summaries
                        .entry(id.into())
                        .or_default()
                        .entry(index)
                        .or_default()
                        .push_str(delta);
                }
            }
            if matches!(method, "item/started" | "item/completed") {
                record_item(
                    recorded,
                    &payload["item"],
                    method == "item/completed",
                    turn_elapsed,
                );
            }
            if method == "turn/completed" {
                if let Some(items) = payload["turn"]["items"].as_array() {
                    for item in items {
                        record_item(recorded, item, false, turn_elapsed);
                    }
                }
            }
        }
        let details = json!({"turn": turn, "method": method, "payload": payload});
        // Deltas go directly to the journal; checkpoints need not rewrite large prompts per token.
        if method.ends_with("Delta") || method.ends_with("/delta") {
            self.append_event(&mut inner, "provider", details);
            if inner.last_snapshot.elapsed() >= Duration::from_secs(2) {
                self.checkpoint(&mut inner);
            }
        } else {
            self.push(&mut inner, "provider", details);
        }
    }

    pub(crate) fn validation_errors(&self, errors: &[String]) {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        let turn = inner.next_turn;
        self.push(
            &mut inner,
            "validation_error",
            json!({"turn": turn, "errors": errors}),
        );
    }

    fn push(&self, inner: &mut RecordingInner, kind: &str, details: Value) {
        let event = self.append_event(inner, kind, details);
        inner.trace.events.push(event);
        self.checkpoint(inner);
    }

    fn append_event(&self, inner: &mut RecordingInner, kind: &str, details: Value) -> Value {
        inner.next_event += 1;
        inner.trace.elapsed_ms = inner.started.elapsed().as_millis();
        let event = json!({
            "sequence": inner.next_event, "at": chrono::Utc::now().to_rfc3339(),
            "elapsedMs": inner.trace.elapsed_ms, "stage": inner.trace.stage,
            "kind": kind, "details": details,
        });
        if let Err(error) = append_journal(inner, &event) {
            self.write_error(&format!("Could not append analysis event: {error:#}"));
        }
        event
    }

    fn checkpoint(&self, inner: &mut RecordingInner) {
        inner.last_snapshot = Instant::now();
        if let Some(journal) = &inner.journal {
            if let Err(error) = journal.sync_data() {
                self.write_error(&format!("Could not flush analysis events: {error:#}"));
            }
        }
        if let Err(error) = save_trace(inner) {
            self.write_error(&format!("Could not save analysis recording: {error:#}"));
        }
    }

    pub(crate) fn write_error(&self, error: &str) {
        self.owner
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .error = Some(error.to_string());
        eprintln!("[analysis-debug] {error}");
    }

    fn finish(&self, outcome: &str, error: Option<String>) {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        inner.trace.outcome = outcome.to_string();
        inner.trace.error = error;
        for turn in inner.trace.turns.values_mut() {
            if turn.outcome == "running" || (outcome == "cancelled" && turn.outcome == "failed") {
                turn.outcome = outcome.to_string();
            }
        }
        self.push(&mut inner, "finished", json!({"outcome": outcome}));
        let mut state = self.owner.state.lock().unwrap_or_else(|p| p.into_inner());
        if state.active_id.as_deref() == Some(&inner.trace.run_id) {
            state.active_id = None;
            state.last_outcome = Some(outcome.to_string());
        }
    }
}

impl RecordingGuard {
    pub(crate) fn finish(mut self, outcome: &str, error: Option<String>) {
        self.recording.finish(outcome, error);
        self.finished = true;
    }
}

impl Drop for RecordingGuard {
    fn drop(&mut self) {
        if !self.finished {
            self.recording.finish(
                "interrupted",
                Some("The analysis task ended before completion.".into()),
            );
        }
    }
}

fn private_directory(path: &Path) -> Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)?;
    Ok(())
}

fn append_journal(inner: &mut RecordingInner, event: &Value) -> Result<()> {
    if inner.journal.is_none() {
        private_directory(&inner.directory)?;
        let mut options = OpenOptions::new();
        options.append(true).create(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        inner.journal = Some(options.open(inner.directory.join("events.jsonl"))?);
    }
    let mut line = serde_json::to_vec(event)?;
    line.push(b'\n');
    inner.journal.as_mut().unwrap().write_all(&line)?;
    Ok(())
}

fn record_item(turn: &mut RecordedTurn, item: &Value, completed: bool, elapsed: u128) {
    let Some(id) = item["id"].as_str() else {
        return;
    };
    if item["type"] == "agentMessage" {
        if let Some(text) = item["text"].as_str().filter(|text| !text.is_empty()) {
            turn.first_output_ms.get_or_insert(elapsed);
            let message = turn.messages.entry(id.into()).or_default();
            if completed || text.len() >= message.text.len() {
                message.text = text.into();
            }
            message.completed |= completed;
        }
    } else if item["type"] == "reasoning" {
        if let Some(summaries) = item["summary"].as_array() {
            for (index, summary) in summaries.iter().enumerate() {
                if let Some(text) = summary.as_str().filter(|text| !text.is_empty()) {
                    turn.reasoning_summaries
                        .entry(id.into())
                        .or_default()
                        .insert(index as i64, text.into());
                }
            }
        }
    }
}

fn save_trace(inner: &RecordingInner) -> Result<()> {
    private_directory(&inner.directory)?;
    atomic_write(
        &inner.directory.join("trace.json"),
        &serde_json::to_vec_pretty(&inner.trace)?,
    )?;
    let mut markdown = format!(
        "# Analysis Recording\n\n- Run: `{}`\n- Outcome: {}\n- Stage: {}\n- Duration: {:.2}s\n- Provider/model: {} / {}\n\nFull source, requests, schemas, responses, and checkpoints: `trace.json`.\nEvery observed event, including streaming deltas: `events.jsonl`.\nThis is an application/app-server trace, not a raw HTTP capture.\nMissing usage or moderation details means none was observed, not zero usage or no filtering.\n\n## Turns\n\n",
        inner.trace.run_id, inner.trace.outcome, inner.trace.stage,
        inner.trace.elapsed_ms as f64 / 1000.0,
        inner.trace.metadata.provenance.provider.as_str(), inner.trace.metadata.provenance.model,
    );
    for (number, turn) in &inner.trace.turns {
        markdown.push_str(&format!(
            "### Turn {number}: {}\n\n- Outcome: {}\n- Duration: {}\n- First provider event: {}\n- First output: {}\n- Provider events: {}\n- Retry notices: {}\n- Requests: [turn-{number:02}-request.json](turn-{number:02}-request.json)\n- Output: [turn-{number:02}-output.md](turn-{number:02}-output.md)\n- Provider summaries: [turn-{number:02}-summaries.md](turn-{number:02}-summaries.md)\n\n",
            turn.stage, turn.outcome, duration_label(turn.duration_ms),
            duration_label(turn.first_provider_event_ms), duration_label(turn.first_output_ms),
            turn.provider_event_count, turn.retry_notices,
        ));
        let application_request = inner
            .trace
            .events
            .iter()
            .find(|event| event["kind"] == "request" && event["details"]["turn"] == *number)
            .map(|event| &event["details"]);
        let provider_requests: Vec<_> = inner
            .trace
            .events
            .iter()
            .filter(|event| {
                event["kind"] == "provider"
                    && event["details"]["turn"] == *number
                    && event["details"]["method"]
                        .as_str()
                        .is_some_and(|m| m.ends_with("/request"))
            })
            .collect();
        atomic_write(
            &inner
                .directory
                .join(format!("turn-{number:02}-request.json")),
            &serde_json::to_vec_pretty(&json!({
                "application": application_request, "appServerRequests": provider_requests,
            }))?,
        )?;
        if let Some(usage) = &turn.token_usage {
            markdown.push_str(&format!("Reported token usage (last and thread total; do not sum updates):\n\n```json\n{}\n```\n\n", serde_json::to_string_pretty(usage)?));
        }
        let mut output = format!("# Turn {number} Output\n\nTurn outcome: {}. Messages are separated by provider item ID; partial output is not a validated analysis.\n", turn.outcome);
        if turn.messages.is_empty() {
            output.push_str("\nNo assistant text was observed.\n");
        }
        for (id, message) in &turn.messages {
            output.push_str(&format!(
                "\n## Item {id} ({})\n\n{}\n",
                if message.completed {
                    "item completed"
                } else {
                    "partial or completion unconfirmed"
                },
                message.text
            ));
        }
        atomic_write(
            &inner.directory.join(format!("turn-{number:02}-output.md")),
            output.as_bytes(),
        )?;
        let mut summaries = format!("# Turn {number} Provider Summaries\n\nThese are provider-exposed reasoning summaries, not hidden reasoning.\n");
        if turn.reasoning_summaries.is_empty() {
            summaries.push_str("\nNo summaries were observed.\n");
        }
        for (id, parts) in &turn.reasoning_summaries {
            for (index, text) in parts {
                summaries.push_str(&format!("\n## Item {id}, part {index}\n\n{text}\n"));
            }
        }
        atomic_write(
            &inner
                .directory
                .join(format!("turn-{number:02}-summaries.md")),
            summaries.as_bytes(),
        )?;
    }
    markdown.push_str("## Lifecycle And Validation Events\n\nStreaming deltas are in `events.jsonl`. Times below are milliseconds since run start.\n\n");
    for event in &inner.trace.events {
        markdown.push_str(&format!(
            "- {} ms: {} / {}",
            event["elapsedMs"],
            event["stage"].as_str().unwrap_or(""),
            event["kind"].as_str().unwrap_or("")
        ));
        if let Some(errors) = event.pointer("/details/errors") {
            markdown.push_str(&format!("\n  {errors}"));
        }
        if let Some(error) = event.pointer("/details/error").and_then(Value::as_str) {
            markdown.push_str(&format!("\n  {error}"));
        }
        if event["kind"] == "provider" {
            let method = event["details"]["method"].as_str().unwrap_or("");
            markdown.push_str(&format!(" / {method} (turn {})", event["details"]["turn"]));
            if matches!(
                method,
                "error"
                    | "model/rerouted"
                    | "turn/moderationMetadata"
                    | "model/safetyBuffering/updated"
                    | "stream/lagged"
                    | "stream/closed"
                    | "thread/context"
            ) {
                markdown.push_str(&format!(
                    "\n\n```json\n{}\n```\n",
                    serde_json::to_string_pretty(&event["details"]["payload"])?
                ));
            }
            if let Some(error) = event
                .pointer("/details/payload/turn/error")
                .filter(|value| !value.is_null())
            {
                markdown.push_str(&format!(
                    "\n\n```json\n{}\n```\n",
                    serde_json::to_string_pretty(error)?
                ));
            }
        }
        markdown.push('\n');
    }
    if let Some(error) = &inner.trace.error {
        markdown.push_str(&format!("\n## Final Error\n\n{error}\n"));
    }
    atomic_write(&inner.directory.join("trace.md"), markdown.as_bytes())
}

fn duration_label(value: Option<u128>) -> String {
    value
        .map(|ms| format!("{:.2}s", ms as f64 / 1000.0))
        .unwrap_or_else(|| "not observed".into())
}

pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let temporary = path.with_extension(format!(
        "{}.tmp",
        path.extension().unwrap_or_default().to_string_lossy()
    ));
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(temporary, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inference::{ReasoningEffort, TurnMessage};

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            Self(std::env::temp_dir().join(format!("ousia-recording-{}", uuid::Uuid::new_v4())))
        }

        fn trace(&self, id: &str) -> Value {
            serde_json::from_slice(&fs::read(self.0.join(id).join("trace.json")).unwrap()).unwrap()
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn metadata() -> RunMetadata {
        RunMetadata {
            document_id: "test-branch".into(),
            title: "A test idea".into(),
            source: "An example paragraph.".into(),
            source_hash: "test-source-hash".into(),
            provenance: InferenceProvenance {
                provider: ousia_inference::InferenceProviderId::OpenAi,
                model: "test-model".into(),
            },
            language: AppLanguage::En,
        }
    }

    fn request() -> TurnRequest {
        TurnRequest {
            instructions: "Examine the text.".into(),
            messages: vec![TurnMessage::user("An example paragraph.")],
            reasoning_effort: ReasoningEffort::High,
            max_output_tokens: 1200,
            output: TurnOutput::JsonSchema {
                schema: json!({"type": "object"}),
            },
        }
    }

    #[test]
    fn release_guard_rejects_arming_and_recording() {
        assert_eq!(
            AVAILABLE,
            cfg!(debug_assertions) && !cfg!(feature = "app-store")
        );
        if AVAILABLE {
            return;
        }
        let owner = AnalysisRecording::default();
        let dir = TestDirectory::new();
        assert!(owner.arm(true).is_err());
        assert!(owner.begin(&dir.0, metadata()).is_none());
        assert!(!owner.status(&dir.0).available);
        assert!(!dir.0.exists());
    }

    #[test]
    fn arming_is_one_shot_and_cannot_attach_to_two_runs() {
        if !AVAILABLE {
            return;
        }
        let owner = AnalysisRecording::default();
        let dir = TestDirectory::new();
        let environment_enabled = std::env::var("OUSIA_ANALYSIS_DEBUG").is_ok_and(|v| v == "1");
        if !environment_enabled {
            assert!(owner.begin(&dir.0, metadata()).is_none());
            assert!(!dir.0.exists());
        }
        owner.arm(true).unwrap();
        assert!(owner.status(&dir.0).armed);
        owner.arm(false).unwrap();
        assert!(!owner.status(&dir.0).armed);
        owner.arm(true).unwrap();
        let guard = owner.begin(&dir.0, metadata()).unwrap();
        let id = guard.recording.id();
        assert!(owner.status(&dir.0).recording);
        assert!(!owner.status(&dir.0).armed);
        assert!(owner.clone().begin(&dir.0, metadata()).is_none());
        assert!(owner.arm(true).is_err());
        guard.finish("completed", None);
        assert_eq!(dir.trace(&id)["outcome"], "completed");
        assert!(!owner.status(&dir.0).recording);
        assert!(!owner.status(&dir.0).armed);
        if !environment_enabled {
            assert!(owner.begin(&dir.0, metadata()).is_none());
        }
        owner.arm(true).unwrap();
        let next = owner.begin(&dir.0, metadata()).unwrap();
        assert_ne!(next.recording.id(), id);
        next.finish("completed", None);
    }

    #[test]
    fn rejected_original_and_repair_keep_requests_responses_and_validation_errors() {
        if !AVAILABLE {
            return;
        }
        let dir = TestDirectory::new();
        let owner = AnalysisRecording::default();
        owner.arm(true).unwrap();
        let guard = owner.begin(&dir.0, metadata()).unwrap();
        let recording = &guard.recording;
        let id = recording.id();
        recording.stage("integrated_argument_analysis");
        for (text, error) in [
            ("original JSON", "missing paragraph"),
            ("repair JSON", "invalid reference"),
        ] {
            let turn = recording.request(&request(), Some("high".into()));
            recording.response(turn, 23, &Ok(TurnResponse { text: text.into() }));
            recording.validation_errors(&[error.into()]);
        }
        guard.finish("failed", Some("Invalid after one repair".into()));
        let trace = dir.trace(&id);
        assert_eq!(trace["outcome"], "failed");
        assert_eq!(trace["error"], "Invalid after one repair");
        assert_eq!(trace["metadata"]["source"], "An example paragraph.");
        let events = trace["events"].as_array().unwrap();
        let responses: Vec<_> = events.iter().filter(|e| e["kind"] == "response").collect();
        assert_eq!(responses.len(), 2);
        assert_eq!(responses[0]["details"]["text"], "original JSON");
        assert_eq!(responses[1]["details"]["text"], "repair JSON");
        let errors: Vec<_> = events
            .iter()
            .filter(|e| e["kind"] == "validation_error")
            .collect();
        assert_eq!(errors[0]["details"]["turn"], 1);
        assert_eq!(errors[1]["details"]["turn"], 2);
        assert_eq!(errors[1]["details"]["errors"], json!(["invalid reference"]));
        let details = &events.iter().find(|e| e["kind"] == "request").unwrap()["details"];
        let keys: Vec<_> = details
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            vec![
                "configuredReasoningEffort",
                "instructions",
                "messages",
                "output",
                "requestedMaxOutputTokens",
                "requestedReasoningEffort",
                "sizes",
                "turn"
            ]
        );
        assert_eq!(details["configuredReasoningEffort"], "high");
        assert_eq!(details["output"]["schema"]["type"], "object");
    }

    #[test]
    fn dropped_task_keeps_pending_request_and_marks_interrupted() {
        if !AVAILABLE {
            return;
        }
        let dir = TestDirectory::new();
        let owner = AnalysisRecording::default();
        owner.arm(true).unwrap();
        let guard = owner.begin(&dir.0, metadata()).unwrap();
        let id = guard.recording.id();
        guard.recording.request(&request(), None);
        assert_eq!(dir.trace(&id)["outcome"], "running");
        drop(guard);
        let trace = dir.trace(&id);
        assert_eq!(trace["outcome"], "interrupted");
        assert!(trace["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["kind"] == "request"));
        assert!(!owner.status(&dir.0).recording);
    }

    #[test]
    fn provider_failure_and_cancellation_keep_their_outcome() {
        if !AVAILABLE {
            return;
        }
        let dir = TestDirectory::new();
        for outcome in ["failed", "cancelled"] {
            let owner = AnalysisRecording::default();
            owner.arm(true).unwrap();
            let guard = owner.begin(&dir.0, metadata()).unwrap();
            let id = guard.recording.id();
            let turn = guard.recording.request(&request(), None);
            guard
                .recording
                .response(turn, 10, &Err(anyhow::anyhow!("provider stopped")));
            guard.finish(outcome, Some("provider stopped".into()));
            assert_eq!(dir.trace(&id)["outcome"], outcome);
            assert_eq!(owner.status(&dir.0).last_outcome.as_deref(), Some(outcome));
        }
    }

    #[test]
    fn write_failure_is_reported_without_failing_the_analysis() {
        if !AVAILABLE {
            return;
        }
        let dir = TestDirectory::new();
        fs::create_dir_all(&dir.0).unwrap();
        let blocked_root = dir.0.join("not-a-directory");
        fs::write(&blocked_root, "occupied").unwrap();
        let owner = AnalysisRecording::default();
        owner.arm(true).unwrap();
        let guard = owner.begin(&blocked_root, metadata()).unwrap();
        guard.recording.request(&request(), None);
        guard.finish("completed", None);
        let status = owner.status(&blocked_root);
        assert!(status.error.unwrap().contains("Could not save"));
        assert_eq!(status.last_outcome.as_deref(), Some("completed"));
        assert!(!status.recording);
        assert!(!status.has_reports);
    }

    #[cfg(unix)]
    #[test]
    fn recordings_use_private_files_and_directories() {
        use std::os::unix::fs::PermissionsExt;
        if !AVAILABLE {
            return;
        }
        let dir = TestDirectory::new();
        let owner = AnalysisRecording::default();
        owner.arm(true).unwrap();
        let guard = owner.begin(&dir.0, metadata()).unwrap();
        let run = dir.0.join(guard.recording.id());
        guard.finish("completed", None);
        assert_eq!(
            fs::metadata(&run).unwrap().permissions().mode() & 0o777,
            0o700
        );
        for name in ["trace.json", "trace.md", "events.jsonl"] {
            assert_eq!(
                fs::metadata(run.join(name)).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        assert_eq!(fs::read_dir(&run).unwrap().count(), 3);
    }
}
