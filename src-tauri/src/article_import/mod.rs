mod browser;
mod layout;
pub(crate) mod security;
mod state;
#[cfg(target_os = "macos")]
mod toolbar;

use state::{ExtractedArticle, Session, ViewState, CAPTURE_LIMIT};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State, Webview};

#[derive(Default)]
pub struct Imports(Mutex<Option<Session>>);

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolbarPresentation {
    accept: String,
    cancel: String,
    error: String,
    accept_enabled: bool,
    cancel_enabled: bool,
}

#[tauri::command]
pub fn article_toolbar_presentation(
    app: AppHandle,
    state: State<'_, Imports>,
    presentation: ToolbarPresentation,
) -> Result<(), String> {
    if presentation.accept.len() > 256
        || presentation.cancel.len() > 256
        || presentation.error.len() > 4096
    {
        return Err("import.failed".into());
    }
    {
        let mut state = state.0.lock().map_err(|_| "import.failed")?;
        let session = state.as_mut().ok_or("import.closed")?;
        session.toolbar_has_error = !presentation.error.is_empty();
    }
    #[cfg(target_os = "macos")]
    toolbar::update(&app, presentation).map_err(|_| "import.failed".to_string())?;
    #[cfg(not(target_os = "macos"))]
    let _ = presentation;
    layout::apply(&app).map_err(|_| "import.failed".into())
}

// Only this narrowly permissioned plugin is reachable from website JavaScript.
pub fn capture_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("article-capture")
        .invoke_handler(|invoke| {
            if !security::allow(&invoke) {
                invoke.resolver.reject("import.denied");
                return true;
            }
            let handler: fn(tauri::ipc::Invoke) -> bool =
                tauri::generate_handler![#![plugin(article_capture)] article_capture_result];
            handler(invoke)
        })
        .build()
}

#[tauri::command]
pub async fn article_open(
    app: AppHandle,
    state: State<'_, Imports>,
    url: String,
    language: String,
) -> Result<(), String> {
    let url = security::web_url(&url)?;
    {
        let mut active = state.0.lock().map_err(|_| "import.failed")?;
        if active.is_some() {
            return Err("import.alreadyOpen".into());
        }
        let language = match language.as_str() {
            "de" | "fr" | "es" => language,
            _ => "en".into(),
        };
        *active = Some(Session::new(url.to_string(), language));
    }
    if let Err(error) = browser::open(&app, url, true) {
        *state.0.lock().unwrap() = None;
        #[cfg(target_os = "macos")]
        toolbar::remove(&app);
        if let Some(window) = app.get_window(security::WINDOW) {
            let _ = window.close();
        }
        eprintln!("[article import] browser creation failed: {error}");
        return Err("import.failed".into());
    }
    Ok(())
}

#[tauri::command]
pub fn article_import_state(state: State<'_, Imports>) -> Result<ViewState, String> {
    let active = state.0.lock().map_err(|_| "import.failed")?;
    Ok(active.as_ref().ok_or("import.closed")?.view.clone())
}

#[tauri::command]
pub fn article_begin_capture(app: AppHandle, state: State<'_, Imports>) -> Result<(), String> {
    let page = app.get_webview(security::PAGE).ok_or("import.closed")?;
    let url = page.url().map_err(|_| "import.failed")?.to_string();
    let mut active = state.0.lock().map_err(|_| "import.failed")?;
    let session = active.as_mut().ok_or("import.closed")?;
    if session.view.url != url {
        session.navigate(url);
        // History API changes may update the URL without a page-load event.
        session.view.phase = "browsing";
    }
    let ticket = session.begin()?;
    page.eval(include_str!("capture.js").replace(
        "__CAPTURE_TICKET__",
        &serde_json::to_string(&ticket).unwrap(),
    ))
    .map_err(|_| {
        session.fail("import.failed");
        "import.failed".into()
    })
}

#[tauri::command]
pub fn article_capture_result(
    app: AppHandle,
    webview: Webview,
    state: State<'_, Imports>,
    ticket: String,
    html: String,
    error: Option<String>,
) -> Result<(), String> {
    if webview.label() != security::PAGE {
        return Err("import.denied".into());
    }
    let url = webview.url().map_err(|_| "import.failed")?.to_string();
    let mut active = state.0.lock().map_err(|_| "import.failed")?;
    let s = active.as_mut().ok_or("import.closed")?;
    if !s.accepts(&ticket, "capturing") || s.view.url != url {
        return Err("import.staleCapture".into());
    }
    if html.len() > CAPTURE_LIMIT || error.is_some() {
        s.fail("import.resourceLimit");
        return Ok(());
    }
    let processor = app
        .get_webview(security::PROCESSOR)
        .ok_or("import.closed")?;
    s.view.phase = "processing";
    let payload = serde_json::json!({"ticket":ticket,"html":html,"url":s.view.url});
    processor
        .eval(format!("window.__ousiaProcessArticle({payload})"))
        .map_err(|_| {
            s.fail("import.failed");
            "import.failed".into()
        })
}

#[tauri::command]
pub fn article_processor_ready(state: State<'_, Imports>) -> Result<(), String> {
    let mut active = state.0.lock().map_err(|_| "import.failed")?;
    active.as_mut().ok_or("import.closed")?.processor_ready = true;
    Ok(())
}

#[tauri::command]
pub fn article_process_result(
    app: AppHandle,
    state: State<'_, Imports>,
    ticket: String,
    article: Option<ExtractedArticle>,
    error: Option<String>,
) -> Result<(), String> {
    let mut active = state.0.lock().map_err(|_| "import.failed")?;
    let s = active.as_mut().ok_or("import.closed")?;
    let published = s.complete(&ticket, article, error.as_deref(), |session, article| {
        crate::document::article::save(
            &app,
            &session.id,
            &article.title,
            &session.view.url,
            &article.original_title,
            &article.markdown,
        )
        .map_err(|error| {
            eprintln!("[article import] save failed: {error}");
        })
    })?;
    let id = s.id.clone();
    drop(active); // Closing the native window must not hold the session lock.
    if published {
        let _ = app.emit_to("main", "article-imported", id);
        article_cancel(app, state)?;
    }
    Ok(())
}

#[tauri::command]
pub fn article_cancel(app: AppHandle, state: State<'_, Imports>) -> Result<(), String> {
    *state.0.lock().map_err(|_| "import.failed")? = None;
    if let Some(window) = app.get_window(security::WINDOW) {
        let _ = window.close();
    }
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.set_focus();
    }
    Ok(())
}

// Exercised only by the isolated native example; never registered as a command.
#[cfg(debug_assertions)]
#[allow(dead_code)]
pub fn open_probe(app: &AppHandle, url: url::Url) -> tauri::Result<()> {
    *app.state::<Imports>().0.lock().unwrap() = Some(Session::new(url.to_string(), "en".into()));
    browser::open(app, url, false)
}

#[cfg(all(debug_assertions, target_os = "macos"))]
#[allow(dead_code)]
pub fn toolbar_probe(app: &AppHandle, click: bool) -> bool {
    toolbar::probe(app, click)
}
