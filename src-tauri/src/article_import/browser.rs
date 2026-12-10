use super::{layout, security::*, Imports};
use tauri::{Manager, WebviewBuilder, WebviewUrl, WindowBuilder, WindowEvent};

pub fn open(app: &tauri::AppHandle, url: url::Url, visible: bool) -> tauri::Result<()> {
    let window = WindowBuilder::new(app, WINDOW)
        .title("")
        .visible(visible)
        .inner_size(1000., 760.)
        .min_inner_size(640., 480.)
        .build()?;
    let local_origin = app.config().build.dev_url.clone();
    let trusted_navigation = move |url: &url::Url| {
        let local = if cfg!(debug_assertions) && local_origin.is_some() {
            local_origin
                .as_ref()
                .is_some_and(|base| base.origin() == url.origin())
        } else {
            url.scheme() == "tauri" || url.host_str() == Some("tauri.localhost")
        };
        local && matches!(url.path(), "/article-import.html" | "/article-process.html")
    };
    let handle = app.clone();
    let loaded = app.clone();
    let (page_bounds, control_bounds) = layout::bounds(tauri::LogicalSize::new(1000., 760.), false);
    window.add_child(
        WebviewBuilder::new(PAGE, WebviewUrl::External(url))
            .incognito(true)
            .on_navigation(move |url| {
                if web_url(url.as_str()).is_err() {
                    return false;
                }
                let state = handle.state::<Imports>();
                let mut state = state.0.lock().unwrap();
                let Some(s) = state.as_mut() else {
                    return false;
                };
                if s.view.phase == "saved" {
                    return false;
                }
                // WebKit reports iframe navigations here too. Only main-frame
                // load events may change the source URL; any navigation still
                // invalidates an in-flight capture conservatively.
                s.generation += 1;
                if s.pending.is_some() {
                    s.fail("import.staleCapture");
                }
                true
            })
            .on_page_load(move |_, payload| {
                let state = loaded.state::<Imports>();
                let mut state = state.0.lock().unwrap();
                if let Some(s) = state.as_mut() {
                    if s.view.phase == "saved" {
                        return;
                    }
                    match payload.event() {
                        tauri::webview::PageLoadEvent::Started => {
                            s.navigate(payload.url().to_string())
                        }
                        tauri::webview::PageLoadEvent::Finished if s.view.phase == "loading" => {
                            s.view.url = payload.url().to_string();
                            s.view.phase = "browsing";
                        }
                        _ => {}
                    }
                }
            })
            .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
            .on_download(|_, _| false),
        page_bounds.position,
        page_bounds.size,
    )?;
    let processor = window.add_child(
        WebviewBuilder::new(PROCESSOR, WebviewUrl::App("article-process.html".into()))
            .on_navigation(trusted_navigation.clone())
            .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
            .on_download(|_, _| false),
        tauri::LogicalPosition::new(0., 0.),
        tauri::LogicalSize::new(1., 1.),
    )?;
    processor.hide()?;
    #[cfg(target_os = "macos")]
    super::toolbar::install(app)?;
    // Trusted controller, separate from the website DOM. macOS uses public
    // native controls; its hidden controller keeps polling until import closes.
    window.add_child(
        WebviewBuilder::new(WINDOW, WebviewUrl::App("article-import.html".into()))
            .background_throttling(tauri::utils::config::BackgroundThrottlingPolicy::Disabled)
            .on_navigation(trusted_navigation)
            .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny),
        control_bounds.position,
        control_bounds.size,
    )?;
    layout::apply(app)?;
    let handle = app.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
            if let Err(error) = layout::apply(&handle) {
                eprintln!("[article import] resize failed: {error}");
            }
        }
        WindowEvent::Destroyed => {
            *handle.state::<Imports>().0.lock().unwrap() = None;
            #[cfg(target_os = "macos")]
            super::toolbar::remove(&handle);
        }
        _ => {}
    });
    let handle = app.clone();
    let session_id = app
        .state::<Imports>()
        .0
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .id
        .clone();
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            let expired = {
                let state = handle.state::<Imports>();
                let mut state = state.0.lock().unwrap();
                match state.as_mut() {
                    Some(s) if s.id == session_id => s.tick(),
                    _ => return,
                }
            };
            if expired {
                *handle.state::<Imports>().0.lock().unwrap() = None;
                if let Some(window) = handle.get_window(WINDOW) {
                    let _ = window.close();
                }
                return;
            }
        }
    });
    Ok(())
}
