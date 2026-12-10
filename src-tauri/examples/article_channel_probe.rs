//! Hidden native regression for GHSA-w28w-mhc8-qvjv. Synthetic data only.
#[path = "../src/article_import/security.rs"]
mod security;
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use tauri::{ipc::Channel, Manager, WebviewBuilder, WebviewUrl, WindowBuilder};

static FOREIGN_DENIED: AtomicBool = AtomicBool::new(false);
const FETCH: &str = "plugin:__TAURI_CHANNEL__|fetch";

#[tauri::command]
fn probe_channel(handler: Channel<String>) {
    handler.send("PRIVATE_FIXTURE_".repeat(5000)).unwrap();
}

#[tauri::command]
fn probe_queue_ready(app: tauri::AppHandle, id: String) {
    // Deliberately give the foreign view the exact queued ID. Secrecy of an ID
    // must not be the boundary, and failed foreign reads must not drain it.
    app.get_webview(security::PAGE)
        .unwrap()
        .eval(format!(
            "window.pendingId={}",
            serde_json::to_string(&id).unwrap()
        ))
        .unwrap();
}

#[tauri::command]
fn probe_owner_done(app: tauri::AppHandle, ok: bool) {
    if ok && FOREIGN_DENIED.load(Ordering::SeqCst) {
        println!(
            "PASS: foreign queued-response fetch denied; owner receives its full large response."
        );
        app.exit(0);
    } else {
        eprintln!(
            "FAIL: owner payload={ok}, foreign fetch denied={}",
            FOREIGN_DENIED.load(Ordering::SeqCst)
        );
        app.exit(1);
    }
}

fn main() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let local = format!("http://127.0.0.1:{port}");
    let remote = format!("http://localhost:{port}/foreign");
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = [0; 4096];
            let n = stream.read(&mut request).unwrap();
            let owner = String::from_utf8_lossy(&request[..n]).starts_with("GET /index.html ");
            let script = if owner {
                r#"
                const api = window.__TAURI_INTERNALS__;
                const invoke = api.invoke.bind(api);
                const originalFetch = window.fetch.bind(window);
                window.fetch = (url, options) => {
                  if (!decodeURIComponent(String(url)).includes('plugin:__TAURI_CHANNEL__|fetch')) return originalFetch(url, options);
                  return new Promise((resolve, reject) => {
                    window.resumeOwner = () => originalFetch(url, options).then(resolve, reject);
                    invoke('probe_queue_ready', {id: new Headers(options.headers).get('Tauri-Channel-Id')});
                  });
                };
                const id = api.transformCallback(data => {
                  if ('message' in data) invoke('probe_owner_done', {ok: data.message === 'PRIVATE_FIXTURE_'.repeat(5000)});
                });
                invoke('probe_channel', {handler: '__CHANNEL__:' + id});
                "#
            } else {
                r#"
                const timer = setInterval(async () => {
                  if (window.pendingId === undefined) return;
                  clearInterval(timer);
                  let html = 'LEAK';
                  try {
                    await window.__TAURI_INTERNALS__.invoke('plugin:__TAURI_CHANNEL__|fetch', null,
                      {headers: {'Tauri-Channel-Id': window.pendingId}});
                  } catch { html = 'DENIED'; }
                  await window.__TAURI_INTERNALS__.invoke('plugin:article-capture|article_capture_result',
                    {ticket:'channel-probe', html, error:null});
                }, 50);
                "#
            };
            let body =
                format!("<!doctype html><html><body><script>{script}</script></body></html>");
            let _ = write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len());
        }
    });
    let mut context = tauri::generate_context!();
    context.config_mut().app.windows.clear();
    context.config_mut().build.dev_url = Some(local.parse().unwrap());
    let app = tauri::Builder::default()
        .plugin(
            tauri::plugin::Builder::<tauri::Wry>::new("article-capture")
                .invoke_handler(|invoke| {
                    if !security::allow(&invoke) {
                        invoke.resolver.reject("Denied");
                        return true;
                    }
                    if let tauri::ipc::InvokeBody::Json(value) = invoke.message.payload() {
                        assert_eq!(value["ticket"], "channel-probe");
                        assert_eq!(
                            value["html"], "DENIED",
                            "Foreign view read another view's response"
                        );
                        FOREIGN_DENIED.store(true, Ordering::SeqCst);
                        invoke
                            .message
                            .webview()
                            .app_handle()
                            .get_webview("main")
                            .unwrap()
                            .eval("window.resumeOwner()")
                            .unwrap();
                    }
                    invoke.resolver.resolve(());
                    true
                })
                .build(),
        )
        .invoke_handler(|invoke| {
            assert_ne!(invoke.message.command(), FETCH);
            if !security::allow(&invoke) {
                invoke.resolver.reject("Denied");
                return true;
            }
            let handler: fn(tauri::ipc::Invoke) -> bool =
                tauri::generate_handler![probe_channel, probe_queue_ready, probe_owner_done];
            handler(invoke)
        })
        .setup(move |app| {
            let window = WindowBuilder::new(app, security::WINDOW)
                .visible(false)
                .build()?;
            window.add_child(
                WebviewBuilder::new(security::PAGE, WebviewUrl::External(remote.parse()?))
                    .incognito(true)
                    .on_navigation(|url| security::web_url(url.as_str()).is_ok()),
                tauri::LogicalPosition::new(0, 0),
                tauri::LogicalSize::new(800, 600),
            )?;
            let owner = WindowBuilder::new(app, "main").visible(false).build()?;
            owner.add_child(
                WebviewBuilder::new(
                    "main",
                    WebviewUrl::External(format!("{local}/index.html").parse()?),
                ),
                tauri::LogicalPosition::new(0, 0),
                tauri::LogicalSize::new(800, 600),
            )?;
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(20));
                eprintln!("Channel isolation probe timed out");
                handle.exit(1);
            });
            Ok(())
        })
        .build(context)
        .unwrap();
    app.run(|_, _| {});
    if !FOREIGN_DENIED.load(Ordering::SeqCst) {
        std::process::exit(1);
    }
}
