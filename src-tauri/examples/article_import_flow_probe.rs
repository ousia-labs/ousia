//! Hidden native end-to-end capture/processor probe. Uses built web assets and
//! synthetic loopback content, never the live app, account, or document database.
#[path = "../src/article_import/mod.rs"]
mod article_import;
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};
use tauri::Manager;

static SAVES: AtomicUsize = AtomicUsize::new(0);
static ATTEMPTS: AtomicUsize = AtomicUsize::new(0);
static FAIL_SAVE: AtomicBool = AtomicBool::new(false);

mod document {
    pub mod article {
        pub fn save(
            _: &tauri::AppHandle,
            _: &str,
            title: &str,
            url: &str,
            original_title: &str,
            body: &str,
        ) -> anyhow::Result<()> {
            anyhow::ensure!(
                body.contains("Dynamic browser text"),
                "Rendered source is missing"
            );
            anyhow::ensure!(body.contains("## Reasons"), "Subtitle is missing");
            anyhow::ensure!(
                title == "Native article" && original_title == title,
                "Extracted title is missing"
            );
            anyhow::ensure!(url.ends_with("/essay"), "Final page URL is missing");
            anyhow::ensure!(
                body.contains(&url.replace("/essay", "/source")),
                "Absolute link is missing"
            );
            anyhow::ensure!(
                body.contains("A retained caption.") && !body.contains("/tracking"),
                "Text-only conversion failed"
            );
            super::super::ATTEMPTS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if super::super::FAIL_SAVE.swap(false, std::sync::atomic::Ordering::SeqCst) {
                anyhow::bail!("Synthetic save failure");
            }
            super::super::SAVES.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        }
    }
}

fn assert_layout(app: &tauri::AppHandle) {
    let window = app.get_window(article_import::security::WINDOW).unwrap();
    let scale = window.scale_factor().unwrap();
    let size = window.inner_size().unwrap().to_logical::<f64>(scale);
    assert_eq!(window.title().unwrap(), "");
    let page = app.get_webview(article_import::security::PAGE).unwrap();
    let controls = app.get_webview(article_import::security::WINDOW).unwrap();
    assert_eq!(
        page.position().unwrap().to_logical::<f64>(scale),
        tauri::LogicalPosition::new(0., 0.)
    );
    let page_size = page.size().unwrap().to_logical::<f64>(scale);
    assert_eq!(page_size, size);
    let position = controls.position().unwrap().to_logical::<f64>(scale);
    let controls_size = controls.size().unwrap().to_logical::<f64>(scale);
    assert!(matches!(controls_size.height, 72. | 120.));
    assert_eq!(
        position,
        tauri::LogicalPosition::new(0., size.height - controls_size.height)
    );
    assert_eq!(controls_size.width, size.width);
}

#[cfg(not(debug_assertions))]
fn main() {
    eprintln!("Run this isolated probe with a debug build.");
}

#[cfg(debug_assertions)]
fn main() {
    let retry = std::env::args().any(|arg| arg == "--retry");
    FAIL_SAVE.store(retry, Ordering::SeqCst);
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.local_addr().unwrap());
    // Same fixture server, distinct origin: exercise remote capability checks.
    let source = base.replace("127.0.0.1", "localhost");
    let processor_requests = Arc::new(AtomicUsize::new(0));
    let requests = processor_requests.clone();
    std::thread::spawn(move || {
        for stream in server.incoming() {
            let mut stream = stream.unwrap();
            let requests = requests.clone();
            std::thread::spawn(move || {
                let mut data = [0; 16384];
                let n = stream.read(&mut data).unwrap_or(0);
                let request = String::from_utf8_lossy(&data[..n]);
                let path = request
                    .lines()
                    .next()
                    .unwrap_or("")
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("/");
                if path == "/start" {
                    let _ = write!(stream, "HTTP/1.1 302 Found\r\nLocation: /essay\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    return;
                }
                let (mime, body) = if path == "/essay" {
                    ("text/html", br#"<!doctype html><html><head><title>Native article</title></head><body>
                      <article><h1>Native article</h1><p>Writing develops an idea through clear claims, supporting reasons, and careful attention to what follows from them. A reader needs enough context to understand why the conclusion matters and how the argument supports it.</p>
                      <h2>Reasons</h2><p id="dynamic">Initial text.</p><p><a href="/source">Source</a></p>
                      <figure><img src="/tracking"><figcaption>A retained caption.</figcaption></figure></article><iframe src="/frame"></iframe>
                      <script>document.getElementById('dynamic').textContent='Dynamic browser text with enough detail to explain the argument and its supporting reasons. This paragraph was produced by JavaScript rather than the initial HTML response.';</script>
                    </body></html>"#.to_vec())
                } else if path.starts_with("/tracking") {
                    if request.to_lowercase().contains("article-process") {
                        requests.fetch_add(1, Ordering::SeqCst);
                    }
                    ("text/plain", b"tracking".to_vec())
                } else {
                    let path = path.trim_start_matches('/').split('?').next().unwrap_or("");
                    assert!(std::path::Path::new(path)
                        .components()
                        .all(|p| matches!(p, std::path::Component::Normal(_))));
                    let mime = if path.ends_with(".js") {
                        "text/javascript"
                    } else if path.ends_with(".css") {
                        "text/css"
                    } else {
                        "text/html"
                    };
                    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join("../dist")
                        .join(path);
                    (mime, std::fs::read(file).unwrap_or_default())
                };
                let _ = write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",body.len());
                let _ = stream.write_all(&body);
            });
        }
    });
    let mut context = tauri::generate_context!();
    context.config_mut().app.windows.clear();
    context.config_mut().build.dev_url = Some(base.parse().unwrap());
    let app = tauri::Builder::default().manage(article_import::Imports::default())
        .plugin(article_import::capture_plugin())
        .invoke_handler(|invoke| {
            if !article_import::security::allow(&invoke) { invoke.resolver.reject("Denied"); return true; }
            let handler: fn(tauri::ipc::Invoke) -> bool = tauri::generate_handler![
                article_import::article_import_state, article_import::article_open,
                article_import::article_toolbar_presentation,
                article_import::article_processor_ready, article_import::article_process_result,
                article_import::article_begin_capture,
                article_import::article_cancel,
            ]; handler(invoke)
        }).setup(move |app| {
            article_import::open_probe(app.handle(), format!("{source}/start").parse()?)?;
            let watchdog = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(40));
                eprintln!("Native flow watchdog expired"); watchdog.exit(1);
            });
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(1000));
                let mut resized = false;
                let mut accepted = 0;
                for _ in 0..60 {
                    std::thread::sleep(Duration::from_millis(500));
                    let state = match article_import::article_import_state(handle.state()) {
                        Ok(state) => state,
                        Err(error) if error == "import.closed" && accepted > 0 => {
                            assert_eq!(SAVES.load(Ordering::SeqCst), 1);
                            assert_eq!(ATTEMPTS.load(Ordering::SeqCst), if retry { 2 } else { 1 });
                            assert_eq!(accepted, if retry { 2 } else { 1 });
                            assert_eq!(processor_requests.load(Ordering::SeqCst), 0);
                            assert!(handle.get_window(article_import::security::WINDOW).is_none());
                            assert!(article_import::article_process_result(handle.clone(), handle.state(), "late".into(), None, None).is_err());
                            println!("PASS: native accept imports and closes without review; icon bar, blur, resize, title/provenance, single publication, stale guards, retry={retry}.");
                            handle.exit(0); return;
                        }
                        Err(error) => panic!("Unexpected import state: {error}"),
                    };
                    if state.phase == "browsing" && (state.error.is_none() || state.error.as_deref() == Some("import.saveFailed")) {
                        assert_layout(&handle);
                        if !resized {
                            handle.get_window(article_import::security::WINDOW).unwrap()
                                .set_size(tauri::LogicalSize::new(1100., 720.)).unwrap();
                            resized = true;
                            continue;
                        }
                        assert_eq!(state.url, format!("{source}/essay"));
                        assert_eq!(SAVES.load(Ordering::SeqCst), 0);
                        assert!(article_import::article_capture_result(handle.clone(), handle.get_webview(article_import::security::PAGE).unwrap(), handle.state(), "forged".into(), "wrong".into(), None).is_err());
                        assert!(article_import::article_process_result(handle.clone(), handle.state(), "forged".into(), None, None).is_err());
                        #[cfg(target_os = "macos")]
                        if article_import::toolbar_probe(&handle, true) { accepted += 1; }
                        #[cfg(not(target_os = "macos"))]
                        if article_import::article_begin_capture(handle.clone(), handle.state()).is_ok() { accepted += 1; }
                    } else if let Some(error) = state.error {
                        eprintln!("Native flow probe failed: {error}"); handle.exit(1); return;
                    }
                }
                eprintln!("Native flow probe timed out"); handle.exit(1);
            });
            Ok(())
        }).build(context).unwrap();
    app.run(|_, event| {
        // Let the probe verify production close/cleanup before its explicit exit.
        if let tauri::RunEvent::ExitRequested {
            code: None, api, ..
        } = event
        {
            api.prevent_exit();
        }
    });
}
