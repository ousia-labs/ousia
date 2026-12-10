use tauri::Manager;

mod api;
mod window_sizing;

use crate::{analysis, article_import, inference};

pub fn run() {
    let app = tauri::Builder::default()
        .manage(article_import::Imports::default())
        .plugin(article_import::capture_plugin())
        .plugin(window_sizing::state_plugin())
        .setup(|app| {
            window_sizing::install(app.handle())?;
            if cfg!(feature = "app-store") {
                if let Err(error) = crate::document::welcome::install(app.handle()) {
                    eprintln!("[welcome] Could not install introduction; will retry on next launch: {error}");
                }
            }
            let inference =
                tauri::async_runtime::block_on(inference::InferenceService::new(app.handle()))?;
            app.manage(api::RuntimeState {
                inference,
                analysis_runs: analysis::runs::AnalysisRuns::default(),
            });
            app.manage(analysis::recording::AnalysisRecording::default());
            Ok(())
        })
        .invoke_handler(|invoke| {
            if !article_import::security::allow(&invoke) {
                invoke.resolver.reject("This view is not authorized to call application commands.");
                return true;
            }
            let handler: fn(tauri::ipc::Invoke) -> bool = tauri::generate_handler![
            article_import::article_open,
            article_import::article_import_state,
            article_import::article_toolbar_presentation,
            article_import::article_begin_capture,
            article_import::article_processor_ready,
            article_import::article_process_result,
            article_import::article_cancel,
            api::list_documents,
            api::save_sidebar_order,
            api::create_document,
            api::create_document_branch,
            api::rename_document_branch,
            api::select_document_branch,
            api::delete_document_branch,
            api::save_draft,
            api::delete_document,
            api::export_document,
            api::copy_document_as_markdown,
            api::load_analysis_snapshot,
            api::mark_analysis_overview_revealed,
            api::refresh_analysis_snapshot,
            api::cancel_analysis,
            api::set_feedback_status,
            api::load_analysis_conversation,
            api::continue_analysis_conversation,
            api::mark_analysis_conversation_message_revealed,
            api::load_guided_revision,
            api::load_document_revision,
            api::prepare_guided_revision,
            api::continue_guided_revision,
            api::change_guided_revision,
            api::mark_guided_message_revealed,
            api::set_working_mode,
            api::get_inference_state,
            api::get_inference_settings,
            api::get_analysis_recording,
            api::set_analysis_recording,
            api::open_analysis_reports,
            api::initialize_application_language,
            api::set_application_language,
            api::get_openai_catalog,
            api::set_openai_selection,
            api::start_openai_login,
            api::sign_out_openai
        ]; handler(invoke) })
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app_handle, event| {
        if matches!(event, tauri::RunEvent::Exit) {
            let runtime = app_handle.state::<api::RuntimeState>();
            tauri::async_runtime::block_on(runtime.inference.shutdown());
        }
    });
}
