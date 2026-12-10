use ousia_inference::codex::{OpenAiCatalog, OpenAiSelection};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::analysis::types::{
    AnalysisConversationContext, AnalysisConversationState, AnalysisSnapshot, FeedbackItem,
    FeedbackStatus,
};
use crate::analysis::{self, conversation as analysis_conversation};
use crate::document::types::{BranchCreationResult, BranchDeletionResult, DocumentListItem};
use crate::document::{self, branch_management, branches, export, ordering};
use crate::guided_revision;
use crate::inference::{
    AppLanguage, InferenceService, InferenceServiceSettings, InferenceState, WorkingMode,
};

pub struct RuntimeState {
    pub inference: InferenceService,
    pub analysis_runs: crate::analysis::runs::AnalysisRuns,
}

#[derive(serde::Deserialize)]
pub struct SetAnalysisRecordingPayload {
    pub armed: bool,
}

#[tauri::command]
pub fn get_analysis_recording(
    app: AppHandle,
    recording: State<'_, crate::analysis::recording::AnalysisRecording>,
) -> Result<crate::analysis::recording::RecordingStatus, String> {
    let root = crate::storage::paths::app_dir(&app)
        .map_err(|e| e.to_string())?
        .join("analysis-debug");
    Ok(recording.status(&root))
}

#[tauri::command]
pub fn set_analysis_recording(
    app: AppHandle,
    recording: State<'_, crate::analysis::recording::AnalysisRecording>,
    payload: SetAnalysisRecordingPayload,
) -> Result<crate::analysis::recording::RecordingStatus, String> {
    recording.arm(payload.armed).map_err(|e| e.to_string())?;
    get_analysis_recording(app, recording)
}

#[tauri::command]
pub fn open_analysis_reports(app: AppHandle) -> Result<(), String> {
    if !crate::analysis::recording::AVAILABLE {
        return Err("Analysis recording is unavailable in release builds.".to_string());
    }
    let root = crate::storage::paths::app_dir(&app)
        .map_err(|e| e.to_string())?
        .join("analysis-debug");
    if !root.is_dir() {
        return Err("No analysis recordings have been saved yet.".to_string());
    }
    app.opener()
        .open_path(root.to_string_lossy().into_owned(), None::<String>)
        .map_err(|e| e.to_string())
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentIdPayload {
    pub document_id: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateDocumentBranchPayload {
    pub document_id: String,
    pub label: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenameDocumentBranchPayload {
    pub document_id: String,
    pub label: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshAnalysisPayload {
    pub document_id: String,
    pub run_id: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateDocumentPayload {
    pub id: String,
    pub title: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveDraftPayload {
    pub document_id: String,
    pub content: String,
    pub title: String,
    pub expected_revision: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportDocumentPayload {
    pub document_id: String,
    pub format: export::ExportFormat,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetOpenAiSelectionPayload {
    pub selection: OpenAiSelection,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetApplicationLanguagePayload {
    pub language: AppLanguage,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitializeApplicationLanguagePayload {
    pub preferred_language: AppLanguage,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetFeedbackStatusPayload {
    pub feedback_id: String,
    pub status: FeedbackStatus,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadAnalysisConversationPayload {
    pub document_id: String,
    pub snapshot_id: String,
    pub context: AnalysisConversationContext,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContinueAnalysisConversationPayload {
    pub document_id: String,
    pub snapshot_id: String,
    pub context: AnalysisConversationContext,
    pub request_id: String,
    pub message: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkAnalysisConversationMessageRevealedPayload {
    pub conversation_id: String,
    pub message_id: String,
}

#[tauri::command]
pub fn list_documents(app: AppHandle) -> Result<Vec<DocumentListItem>, String> {
    document::list_documents(&app).map_err(|error| error.to_string())
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveSidebarOrderPayload {
    pub ids: Vec<String>,
    pub parent_id: Option<String>,
}

#[tauri::command]
pub fn save_sidebar_order(app: AppHandle, payload: SaveSidebarOrderPayload) -> Result<(), String> {
    match payload.parent_id {
        Some(parent_id) => ordering::save_branches(&app, &parent_id, &payload.ids),
        None => ordering::save_ideas(&app, &payload.ids),
    }
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn create_document(app: AppHandle, payload: CreateDocumentPayload) -> Result<i64, String> {
    document::create_document(&app, &payload.id, &payload.title).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn create_document_branch(
    app: AppHandle,
    payload: CreateDocumentBranchPayload,
) -> Result<BranchCreationResult, String> {
    branches::create(&app, &payload.document_id, &payload.label).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn rename_document_branch(
    app: AppHandle,
    payload: RenameDocumentBranchPayload,
) -> Result<String, String> {
    branches::rename_label(&app, &payload.document_id, &payload.label)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn select_document_branch(app: AppHandle, payload: DocumentIdPayload) -> Result<(), String> {
    branches::select(&app, &payload.document_id).map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn delete_document_branch(
    app: AppHandle,
    runtime: State<'_, RuntimeState>,
    payload: DocumentIdPayload,
) -> Result<BranchDeletionResult, String> {
    let removal = branch_management::delete_branch(&app, &payload.document_id, |id| {
        runtime.analysis_runs.cancel_document(id)
    })
    .map_err(|error| error.to_string())?;
    for thread in removal.threads {
        runtime.inference.retire_openai_thread(&thread).await;
    }
    Ok(removal.result)
}

#[tauri::command]
pub fn save_draft(app: AppHandle, payload: SaveDraftPayload) -> Result<String, String> {
    document::save_draft_checked(
        &app,
        &payload.document_id,
        &payload.content,
        &payload.title,
        &payload.expected_revision,
    )
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn delete_document(
    app: AppHandle,
    runtime: State<'_, RuntimeState>,
    payload: DocumentIdPayload,
) -> Result<(), String> {
    let ids = branches::idea_document_ids(&app, &payload.document_id)
        .map_err(|error| error.to_string())?;
    for id in &ids {
        runtime.analysis_runs.cancel_document(id);
    }
    let threads = branches::provider_threads(&app, &ids).map_err(|error| error.to_string())?;
    branches::delete_idea(&app, &payload.document_id).map_err(|error| error.to_string())?;
    for thread in threads {
        runtime.inference.retire_openai_thread(&thread).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn export_document(
    app: AppHandle,
    payload: ExportDocumentPayload,
) -> Result<bool, String> {
    export::export_document(&app, &payload.document_id, payload.format)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn copy_document_as_markdown(
    app: AppHandle,
    payload: DocumentIdPayload,
) -> Result<(), String> {
    export::copy_document_as_markdown(&app, &payload.document_id).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn load_analysis_snapshot(
    app: AppHandle,
    payload: DocumentIdPayload,
) -> Result<Option<AnalysisSnapshot>, String> {
    analysis::load_selected_snapshot(&app, &payload.document_id).map_err(|error| error.to_string())
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkAnalysisOverviewRevealedPayload {
    pub document_id: String,
    pub snapshot_id: String,
}

#[tauri::command]
pub fn mark_analysis_overview_revealed(
    app: AppHandle,
    payload: MarkAnalysisOverviewRevealedPayload,
) -> Result<(), String> {
    analysis::mark_overview_revealed(&app, &payload.document_id, &payload.snapshot_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn refresh_analysis_snapshot(
    app: AppHandle,
    runtime: State<'_, RuntimeState>,
    payload: RefreshAnalysisPayload,
) -> Result<Option<AnalysisSnapshot>, String> {
    let run = runtime
        .analysis_runs
        .start(&payload.document_id, &payload.run_id)
        .map_err(|error| error.to_string())?;
    let result = analysis::refresh_analysis_with_progress(
        &app,
        &runtime.inference,
        &payload.document_id,
        &payload.run_id,
        &run.cancellation,
    )
    .await;
    if let Some(error) = run.cancellation.interruption_error() {
        return Err(format!(
            "Analysis stopped, but the provider could not confirm interruption: {error}"
        ));
    }
    if run.cancellation.is_cancelled() {
        return Ok(None);
    }
    result.map(Some).map_err(|error| error.to_string())
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuidedTurnPayload {
    pub document_id: String,
    pub snapshot_id: String,
    pub request_id: String,
    pub message: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuidedEpochPayload {
    pub document_id: String,
    pub snapshot_id: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuidedRevisionPayload {
    pub document_id: String,
    pub proposal_id: String,
    pub action: guided_revision::RevisionAction,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuidedRevealPayload {
    pub document_id: String,
    pub message_id: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkingModePayload {
    pub document_id: String,
    pub working_mode: WorkingMode,
}

#[tauri::command]
pub fn set_working_mode(
    app: AppHandle,
    payload: WorkingModePayload,
) -> Result<WorkingMode, String> {
    branches::set_working_mode(&app, &payload.document_id, payload.working_mode)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn load_guided_revision(
    app: AppHandle,
    payload: DocumentIdPayload,
) -> Result<guided_revision::GuidedState, String> {
    guided_revision::load(&app, &payload.document_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn load_document_revision(
    app: AppHandle,
    payload: DocumentIdPayload,
) -> Result<guided_revision::GuidedDocument, String> {
    document::with_lock(&payload.document_id, || {
        guided_revision::recover(&app, &payload.document_id)?;
        guided_revision::read_document(&app, &payload.document_id)
    })
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn prepare_guided_revision(
    app: AppHandle,
    payload: GuidedEpochPayload,
) -> Result<guided_revision::GuidedState, String> {
    guided_revision::begin_epoch(&app, &payload.document_id, &payload.snapshot_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn continue_guided_revision(
    app: AppHandle,
    runtime: State<'_, RuntimeState>,
    payload: GuidedTurnPayload,
) -> Result<Option<guided_revision::GuidedState>, String> {
    let run = runtime
        .analysis_runs
        .start(
            &payload.document_id,
            &format!("guided:{}", payload.request_id),
        )
        .map_err(|e| e.to_string())?;
    let result = guided_revision::continue_turn(
        &app,
        &runtime.inference,
        &payload.document_id,
        &payload.snapshot_id,
        &payload.request_id,
        &payload.message,
        &run.cancellation,
    )
    .await;
    if let Some(error) = run.cancellation.interruption_error() {
        return Err(error);
    }
    if run.cancellation.is_cancelled() {
        return Ok(None);
    }
    result.map(Some).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn change_guided_revision(
    app: AppHandle,
    runtime: State<'_, RuntimeState>,
    payload: GuidedRevisionPayload,
) -> Result<guided_revision::GuidedState, String> {
    let _run = runtime
        .analysis_runs
        .start(
            &payload.document_id,
            &format!("revision:{}", uuid::Uuid::new_v4()),
        )
        .map_err(|e| e.to_string())?;
    guided_revision::revision(
        &app,
        &payload.document_id,
        &payload.proposal_id,
        payload.action,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn mark_guided_message_revealed(
    app: AppHandle,
    payload: GuidedRevealPayload,
) -> Result<(), String> {
    guided_revision::mark_revealed(&app, &payload.document_id, &payload.message_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn cancel_analysis(runtime: State<'_, RuntimeState>, payload: RefreshAnalysisPayload) -> bool {
    runtime
        .analysis_runs
        .cancel(&payload.document_id, &payload.run_id)
}

#[tauri::command]
pub fn set_feedback_status(
    app: AppHandle,
    payload: SetFeedbackStatusPayload,
) -> Result<FeedbackItem, String> {
    analysis::set_feedback_status(&app, &payload.feedback_id, payload.status)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn load_analysis_conversation(
    app: AppHandle,
    payload: LoadAnalysisConversationPayload,
) -> Result<AnalysisConversationState, String> {
    analysis_conversation::load(
        &app,
        &payload.document_id,
        &payload.snapshot_id,
        payload.context,
    )
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn continue_analysis_conversation(
    app: AppHandle,
    runtime: State<'_, RuntimeState>,
    payload: ContinueAnalysisConversationPayload,
) -> Result<Option<AnalysisConversationState>, String> {
    uuid::Uuid::parse_str(&payload.request_id)
        .map_err(|_| "The conversation request id is invalid.".to_string())?;
    let run_id = format!("feedback:{}", payload.request_id);
    let run = runtime
        .analysis_runs
        .start(&payload.document_id, &run_id)
        .map_err(|error| error.to_string())?;
    let result = analysis_conversation::continue_turn(
        &app,
        &runtime.inference,
        &payload.document_id,
        &payload.snapshot_id,
        payload.context,
        &payload.request_id,
        &payload.message,
        &run.cancellation,
    )
    .await;
    if let Some(error) = run.cancellation.interruption_error() {
        return Err(format!(
            "The response stopped, but the provider could not confirm interruption: {error}"
        ));
    }
    if run.cancellation.is_cancelled() {
        return Ok(None);
    }
    result.map(Some).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn mark_analysis_conversation_message_revealed(
    app: AppHandle,
    payload: MarkAnalysisConversationMessageRevealedPayload,
) -> Result<(), String> {
    analysis_conversation::mark_message_revealed(
        &app,
        &payload.conversation_id,
        &payload.message_id,
    )
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn get_inference_state(
    runtime: State<'_, RuntimeState>,
) -> Result<InferenceState, String> {
    runtime
        .inference
        .refresh_openai_state()
        .await
        .map_err(|error| error.to_string())?;
    Ok(runtime.inference.state())
}

#[tauri::command]
pub fn get_inference_settings(runtime: State<'_, RuntimeState>) -> InferenceServiceSettings {
    runtime.inference.settings()
}

#[tauri::command]
pub fn initialize_application_language(
    runtime: State<'_, RuntimeState>,
    payload: InitializeApplicationLanguagePayload,
) -> Result<InferenceServiceSettings, String> {
    runtime
        .inference
        .initialize_language(payload.preferred_language)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn set_application_language(
    runtime: State<'_, RuntimeState>,
    payload: SetApplicationLanguagePayload,
) -> Result<InferenceServiceSettings, String> {
    runtime
        .inference
        .set_language(payload.language)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn get_openai_catalog(runtime: State<'_, RuntimeState>) -> Result<OpenAiCatalog, String> {
    runtime
        .inference
        .open_ai_catalog()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_openai_selection(
    runtime: State<'_, RuntimeState>,
    payload: SetOpenAiSelectionPayload,
) -> Result<OpenAiCatalog, String> {
    runtime
        .inference
        .set_open_ai_selection(payload.selection)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn start_openai_login(
    app: AppHandle,
    runtime: State<'_, RuntimeState>,
) -> Result<String, String> {
    let auth_url = runtime
        .inference
        .start_openai_login()
        .await
        .map_err(|error| error.to_string())?;
    if let Err(error) = app.opener().open_url(auth_url.clone(), None::<String>) {
        runtime.inference.cancel_openai_login().await;
        return Err(error.to_string());
    }
    Ok(auth_url)
}

#[tauri::command]
pub async fn sign_out_openai(runtime: State<'_, RuntimeState>) -> Result<(), String> {
    runtime
        .inference
        .sign_out_openai()
        .await
        .map_err(|error| error.to_string())
}
