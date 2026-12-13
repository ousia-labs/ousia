//! Hidden release-protocol regression. No document store, account, or inference service.
#[path = "../src/article_import/security.rs"]
#[allow(dead_code)]
mod security;

use std::time::Duration;
use tauri::{Manager, WebviewWindowBuilder};

const PAGE: &[u8] = br#"<!doctype html><script>
  const { invoke } = window.__TAURI_INTERNALS__;
  invoke("list_documents").then(docs => {
    if (docs[0] === "fixture") return invoke("get_inference_state");
  });
</script>"#;

fn main() {
    assert!(
        !tauri::is_dev(),
        "Run with --features tauri/custom-protocol"
    );
    let mut context = tauri::generate_context!();
    let main = context.config_mut().app.windows.remove(0);
    context.config_mut().app.windows.clear();
    let app = tauri::Builder::default()
        .invoke_handler(|invoke| {
            let view = invoke.message.webview_ref();
            let command = invoke.message.command();
            let allowed = security::allow(&invoke);
            println!(
                "{command} window={} view={} url={} allowed={allowed}",
                view.window_ref().label(),
                view.label(),
                view.url().unwrap()
            );
            match (allowed, command) {
                (true, "list_documents") => invoke.resolver.resolve(["fixture"]),
                (true, "get_inference_state") => view.app_handle().exit(0),
                _ => view.app_handle().exit(1),
            }
            true
        })
        .setup(move |app| {
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(15));
                eprintln!("Workspace command probe timed out");
                handle.exit(1);
            });
            WebviewWindowBuilder::from_config(app, &main)?
                .visible(false)
                .incognito(true)
                .on_web_resource_request(|_, response| *response.body_mut() = PAGE.into())
                .build()?;
            Ok(())
        })
        .build(context)
        .unwrap();
    std::process::exit(app.run_return(|_, _| {}));
}
