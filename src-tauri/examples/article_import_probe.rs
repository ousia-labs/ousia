//! Real WebKit/WebView2 IPC gate. Hidden synthetic page; no user database or screenshots.
#[path = "../src/article_import/security.rs"]
mod security;
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use tauri::{Manager, WebviewBuilder, WebviewUrl, WindowBuilder};

fn main() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = [0; 4096];
            let _ = stream.read(&mut request);
            let body = r#"<!doctype html><html><body><article>Initial article.</article><script>
                (async () => {
                  const denied = [];
                  for (const cmd of ['load_document_revision','get_inference_state','article_begin_capture','plugin:event|listen']) {
                    try { await window.__TAURI_INTERNALS__.invoke(cmd, {}); denied.push(false); }
                    catch { denied.push(true); }
                  }
                  document.querySelector('article').textContent = 'RENDERED_GATE_' + JSON.stringify(denied);
                })();
            </script></body></html>"#;
            let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
        }
    });
    let passed = Arc::new(AtomicBool::new(false));
    let result = passed.clone();
    let mut context = tauri::generate_context!();
    context.config_mut().app.windows.clear();
    let app = tauri::Builder::default().plugin(tauri::plugin::Builder::<tauri::Wry>::new("article-capture").invoke_handler(move |invoke| {
        if !security::allow(&invoke) { invoke.resolver.reject("Import view is not authorized"); return true; }
        assert_eq!(invoke.message.command(), "article_capture_result");
        if let tauri::ipc::InvokeBody::Json(value) = invoke.message.payload() {
            if value["ticket"] == "native-probe" && value["html"].as_str().is_some_and(|html|
                html.contains("RENDERED_GATE_[true,true,true,true]")) {
                result.store(true, Ordering::SeqCst);
                println!("PASS: real native IPC denies app/plugin access; rendered DOM capture returned.");
                invoke.message.webview().app_handle().exit(0);
            }
        }
        invoke.resolver.resolve(());
        true
    }).build()).invoke_handler(|invoke| {
        invoke.resolver.reject("Import view is not authorized");
        true
    }).setup(move |app| {
        let window = WindowBuilder::new(app, security::WINDOW).visible(false).build()?;
        window.add_child(WebviewBuilder::new(security::PAGE, WebviewUrl::External(url.parse()?))
            .incognito(true).on_navigation(|url| security::web_url(url.as_str()).is_ok())
            .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
            .on_download(|_, _| false), tauri::LogicalPosition::new(0,0), tauri::LogicalSize::new(800,600))?;
        let handle = app.handle().clone();
        std::thread::spawn(move || {
            for _ in 0..20 {
                std::thread::sleep(Duration::from_millis(500));
                if let Some(view) = handle.get_webview(security::PAGE) {
                    let _ = view.eval(include_str!("../src/article_import/capture.js")
                        .replace("__CAPTURE_TICKET__", "\"native-probe\""));
                }
            }
            handle.exit(1);
        });
        Ok(())
    }).build(context).unwrap();
    app.run(|_, _| {});
    if !passed.load(Ordering::SeqCst) {
        std::process::exit(1);
    }
}
