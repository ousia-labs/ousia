use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, Context, Result};
use serde::Serialize;
use serde_json::{json, Value};
use tauri::AppHandle;

use super::codex::{
    CodexExecutor, CodexInference, OpenAiCatalog, OpenAiSelection, SelectionStatus,
};
use super::{
    AppLanguage, Cancellation, InferenceProvenance, InferenceState, TurnRequest, TurnResponse,
};
use crate::storage::paths;
use tokio::sync::Mutex as AsyncMutex;

#[cfg(test)]
mod tests;

const SETTINGS_FILENAME: &str = "settings.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InferenceServiceSettings {
    pub language: AppLanguage,
    pub open_ai_selection: Option<OpenAiSelection>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkingMode {
    #[default]
    Feedback,
    Guided,
}

#[derive(Clone)]
pub struct InferenceService {
    inner: Arc<InferenceServiceInner>,
}

struct InferenceServiceInner {
    open_ai: CodexInference,
    language: Mutex<AppLanguage>,
    selection_operation: AsyncMutex<()>,
    settings_path: PathBuf,
}

#[derive(Clone)]
pub struct InferenceExecutor {
    inner: CodexExecutor,
    language: AppLanguage,
    cancellation: Option<Cancellation>,
    recording: Option<crate::analysis::recording::RunRecording>,
}

pub(crate) use ousia_inference::{ConversationTurnRequest, ConversationTurnResponse};

impl InferenceService {
    pub async fn new(app: &AppHandle) -> Result<Self> {
        let app_data_dir = paths::app_dir(app)?;
        let settings_path = app_data_dir.join(SETTINGS_FILENAME);
        let language = load_application_language(&settings_path)?.unwrap_or_default();
        let selection = load_open_ai_selection(&settings_path)?;
        let open_ai = CodexInference::new(app_data_dir, selection);
        Ok(Self {
            inner: Arc::new(InferenceServiceInner {
                open_ai,
                language: Mutex::new(language),
                selection_operation: AsyncMutex::new(()),
                settings_path,
            }),
        })
    }

    pub fn state(&self) -> InferenceState {
        self.inner.open_ai.state()
    }

    pub async fn refresh_openai_state(&self) -> Result<()> {
        self.inner.open_ai.refresh_state().await;
        Ok(())
    }

    pub async fn open_ai_catalog(&self) -> Result<OpenAiCatalog> {
        let _operation = self.inner.selection_operation.lock().await;
        let catalog = self.inner.open_ai.refresh_catalog().await;
        if self.inner.open_ai.selection().is_none() && catalog.status == SelectionStatus::Ready {
            if let Some(selection) = &catalog.selection {
                self.persist_open_ai_selection(selection)?;
            }
        }
        Ok(catalog)
    }

    fn persist_open_ai_selection(&self, selection: &OpenAiSelection) -> Result<()> {
        save_setting(
            &self.inner.settings_path,
            "openAiSelection",
            serde_json::to_value(selection)?,
        )?;
        self.inner
            .open_ai
            .restore_selection(Some(selection.clone()));
        Ok(())
    }

    pub async fn set_open_ai_selection(&self, selection: OpenAiSelection) -> Result<OpenAiCatalog> {
        let _operation = self.inner.selection_operation.lock().await;
        let models = self.inner.open_ai.list_models().await?;
        selection.validate(&models)?;
        self.persist_open_ai_selection(&selection)?;
        Ok(OpenAiCatalog::new(models, Some(selection)))
    }

    pub(crate) async fn retire_openai_thread(&self, thread_id: &str) {
        let _ = self.inner.open_ai.delete_thread(thread_id).await;
    }

    pub fn settings(&self) -> InferenceServiceSettings {
        InferenceServiceSettings {
            language: self.language(),
            open_ai_selection: self.inner.open_ai.selection(),
        }
    }

    pub fn initialize_language(
        &self,
        preferred_language: AppLanguage,
    ) -> Result<InferenceServiceSettings> {
        let language =
            initialize_application_language(&self.inner.settings_path, preferred_language)?;
        *self
            .inner
            .language
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = language;
        Ok(self.settings())
    }

    pub fn set_language(&self, language: AppLanguage) -> Result<InferenceServiceSettings> {
        save_setting(
            &self.inner.settings_path,
            "applicationLanguage",
            serde_json::to_value(language)?,
        )?;
        *self
            .inner
            .language
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = language;
        Ok(self.settings())
    }

    pub async fn executor(&self) -> Result<InferenceExecutor> {
        self.open_ai_catalog().await?;
        let _operation = self.inner.selection_operation.lock().await;
        Ok(InferenceExecutor {
            inner: self.inner.open_ai.executor().await?,
            language: self.language(),
            cancellation: None,
            recording: None,
        })
    }

    pub async fn start_openai_login(&self) -> Result<String> {
        self.inner.open_ai.start_login().await
    }

    pub async fn cancel_openai_login(&self) {
        self.inner.open_ai.cancel_login().await;
    }

    pub async fn sign_out_openai(&self) -> Result<()> {
        let _operation = self.inner.selection_operation.lock().await;
        self.inner.open_ai.sign_out().await
    }

    pub async fn shutdown(&self) {
        self.inner.open_ai.shutdown().await;
    }

    fn language(&self) -> AppLanguage {
        *self
            .inner
            .language
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl InferenceExecutor {
    #[cfg(test)]
    pub(crate) fn from_codex(inner: CodexExecutor) -> Self {
        Self {
            inner,
            language: AppLanguage::En,
            cancellation: None,
            recording: None,
        }
    }

    pub fn language(&self) -> AppLanguage {
        self.language
    }

    pub(crate) fn with_recording(
        mut self,
        recording: Option<crate::analysis::recording::RunRecording>,
    ) -> Self {
        self.recording = recording;
        self
    }

    pub(crate) fn recording(&self) -> Option<&crate::analysis::recording::RunRecording> {
        self.recording.as_ref()
    }

    pub(crate) fn record_stage(&self, stage: &str) {
        if let Some(recording) = &self.recording {
            recording.stage(stage);
        }
    }

    pub(crate) fn record_validation_errors(&self, errors: &[String]) {
        if let Some(recording) = &self.recording {
            recording.validation_errors(errors);
        }
    }

    pub(crate) fn is_cancelled(&self) -> bool {
        self.cancellation
            .as_ref()
            .is_some_and(Cancellation::is_cancelled)
    }

    pub fn with_cancellation(mut self, cancellation: Cancellation) -> Self {
        self.cancellation = Some(cancellation);
        self
    }

    pub fn publish<T>(&self, publish: impl FnOnce() -> Result<T>) -> Result<T> {
        match &self.cancellation {
            Some(cancellation) => cancellation.publish(publish),
            None => publish(),
        }
    }

    pub fn provenance(&self) -> InferenceProvenance {
        self.inner.provenance()
    }

    pub async fn complete(&self, request: TurnRequest) -> Result<TurnResponse> {
        if let Some(cancellation) = &self.cancellation {
            cancellation.check()?;
        }
        let started = std::time::Instant::now();
        let recorded_turn = self.recording.as_ref().map(|recording| {
            recording.request(&request, Some(self.inner.configured_reasoning_effort()))
        });
        let result = self
            .inner
            .complete_with_recording(
                request,
                self.cancellation.as_ref(),
                self.recording
                    .as_ref()
                    .zip(recorded_turn)
                    .map(|(run, turn)| {
                        let run = run.clone();
                        Arc::new(move |method: &str, payload: Value| {
                            run.provider_event(turn, method, payload);
                        }) as ousia_inference::EventRecorder
                    }),
            )
            .await;
        if let (Some(recording), Some(turn)) = (&self.recording, recorded_turn) {
            recording.response(turn, started.elapsed().as_millis(), &result);
        }
        result
    }

    pub(crate) async fn complete_conversation(
        &self,
        request: ConversationTurnRequest,
    ) -> Result<ConversationTurnResponse> {
        if let Some(cancellation) = &self.cancellation {
            cancellation.check()?;
        }
        self.inner
            .complete_managed_conversation(request, self.cancellation.as_ref())
            .await
    }

    pub(crate) async fn retire_conversation_thread(&self, thread_id: &str) -> Result<()> {
        self.inner.delete_thread(thread_id).await
    }
}

fn load_application_language(path: &Path) -> Result<Option<AppLanguage>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(error)
                .with_context(|| format!("Failed to read app settings at {}.", path.display()))
        }
    };
    let value: Value = serde_json::from_reader(file)
        .with_context(|| format!("App settings are invalid at {}.", path.display()))?;
    value
        .get("applicationLanguage")
        .cloned()
        .map(serde_json::from_value)
        .transpose()
        .context("The saved application language is invalid.")
}

fn load_open_ai_selection(path: &Path) -> Result<Option<OpenAiSelection>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let value: Value = serde_json::from_reader(file)?;
    Ok(OpenAiSelection::decode_saved(
        value.get("openAiSelection").cloned(),
    ))
}

fn initialize_application_language(path: &Path, preferred: AppLanguage) -> Result<AppLanguage> {
    if let Some(language) = load_application_language(path)? {
        return Ok(language);
    }
    save_setting(
        path,
        "applicationLanguage",
        serde_json::to_value(preferred)?,
    )?;
    Ok(preferred)
}

pub(super) fn save_setting(path: &Path, name: &str, value: Value) -> Result<()> {
    static SETTINGS_WRITE: Mutex<()> = Mutex::new(());
    let _write = SETTINGS_WRITE.lock().unwrap_or_else(|p| p.into_inner());
    if name.trim().is_empty() {
        return Err(anyhow!("A settings key cannot be empty."));
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut settings = match File::open(path) {
        Ok(file) => serde_json::from_reader::<_, Value>(file)
            .with_context(|| format!("App settings are invalid at {}.", path.display()))?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => json!({}),
        Err(error) => {
            return Err(error)
                .with_context(|| format!("Failed to read app settings at {}.", path.display()))
        }
    };
    settings
        .as_object_mut()
        .ok_or_else(|| anyhow!("App settings must be a JSON object."))?
        .insert(name.to_string(), value);

    let temporary = path.with_extension(format!("json.tmp-{}", std::process::id()));
    let write_result = (|| -> Result<()> {
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&temporary)
            .with_context(|| {
                format!("Failed to create app settings at {}.", temporary.display())
            })?;
        serde_json::to_writer_pretty(&mut file, &settings)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        std::fs::rename(&temporary, path)?;
        Ok(())
    })();
    if write_result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    write_result
}
