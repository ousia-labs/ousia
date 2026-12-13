//! Caller identity comes from Tauri, never from an IPC argument.
use tauri::{ipc::Invoke, Manager, Runtime};
use url::Url;

pub const WINDOW: &str = "article-import";
pub const PAGE: &str = "article-page";
pub const PROCESSOR: &str = "article-processor";

pub fn web_url(value: &str) -> Result<Url, String> {
    let url = Url::parse(value.trim()).map_err(|_| "import.invalidUrl")?;
    if !matches!(url.scheme(), "https" | "http")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || value.len() > 8192
    {
        return Err("import.invalidUrl".into());
    }
    Ok(url)
}

pub fn caller_allowed(label: &str, window: &str, local: bool, command: &str) -> bool {
    match label {
        "main" => {
            window == "main"
                && local
                && !matches!(
                    command,
                    "article_capture_result"
                        | "article_processor_ready"
                        | "article_process_result"
                        | "article_toolbar_presentation"
                )
        }
        WINDOW => {
            window == WINDOW
                && local
                && matches!(
                    command,
                    "article_import_state"
                        | "article_toolbar_presentation"
                        | "article_begin_capture"
                        | "article_cancel"
                )
        }
        PROCESSOR => {
            window == WINDOW
                && local
                && matches!(
                    command,
                    "article_processor_ready" | "article_process_result"
                )
        }
        PAGE => window == WINDOW && command == "article_capture_result",
        _ => false,
    }
}

pub fn allow<R: Runtime>(invoke: &Invoke<R>) -> bool {
    let view = invoke.message.webview_ref();
    let Ok(url) = view.url() else {
        return false;
    };
    let dev_url = view
        .app_handle()
        .config()
        .build
        .dev_url
        .as_ref()
        .filter(|_| cfg!(debug_assertions) && tauri::is_dev());
    caller_allowed(
        view.label(),
        view.window_ref().label(),
        trusted_page(view.label(), &url, dev_url),
        invoke.message.command(),
    )
}

fn trusted_page(label: &str, url: &Url, dev_url: Option<&Url>) -> bool {
    if !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    let local = match dev_url {
        Some(base) => base.origin() == url.origin(),
        None => {
            url.port().is_none()
                && matches!(
                    (url.scheme(), url.host_str()),
                    ("tauri", Some("localhost")) | ("http" | "https", Some("tauri.localhost"))
                )
        }
    };
    local
        && match label {
            // Tauri serves index.html at tauri://localhost with no trailing slash on macOS.
            "main" => matches!(url.path(), "" | "/" | "/index.html"),
            WINDOW => url.path() == "/article-import.html",
            PROCESSOR => url.path() == "/article-process.html",
            _ => false,
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packaged_workspace_accepts_the_native_root_and_index() {
        for value in [
            "tauri://localhost",
            "tauri://localhost/",
            "tauri://localhost/index.html",
            "http://tauri.localhost/",
            "https://tauri.localhost/index.html",
        ] {
            let url = Url::parse(value).unwrap();
            let local = trusted_page("main", &url, None);
            assert!(
                caller_allowed("main", "main", local, "list_documents"),
                "{value}"
            );
            assert!(!caller_allowed("main", WINDOW, local, "list_documents"));
            assert!(!trusted_page(WINDOW, &url, None));
            assert!(!trusted_page(PROCESSOR, &url, None));
        }
    }

    #[test]
    fn workspace_rejects_other_origins_and_import_pages() {
        for value in [
            "tauri://other",
            "tauri://localhost.example",
            "tauri://user@localhost",
            "tauri://localhost:1440",
            "http://localhost:1440/",
            "https://tauri.localhost:1440/",
            "https://example.org/index.html",
            "tauri://localhost/other",
            "tauri://localhost/article-import.html",
            "tauri://localhost/article-process.html",
        ] {
            assert!(
                !trusted_page("main", &Url::parse(value).unwrap(), None),
                "{value}"
            );
        }
        let controls = Url::parse("tauri://localhost/article-import.html").unwrap();
        let processor = Url::parse("tauri://localhost/article-process.html").unwrap();
        assert!(trusted_page(WINDOW, &controls, None));
        assert!(trusted_page(PROCESSOR, &processor, None));
        assert!(!trusted_page(WINDOW, &processor, None));
        assert!(!trusted_page(PROCESSOR, &controls, None));
    }

    #[test]
    fn development_uses_only_the_configured_origin() {
        let dev = Url::parse("http://localhost:1440").unwrap();
        let other = Url::parse("http://localhost:1441").unwrap();
        assert!(trusted_page("main", &dev, Some(&dev)));
        assert!(!trusted_page("main", &other, Some(&dev)));
    }

    #[test]
    fn remote_views_have_only_the_capture_return_channel() {
        for command in [
            "list_documents",
            "load_document_revision",
            "get_inference_state",
            "article_begin_capture",
            "article_cancel",
            "article_toolbar_presentation",
            "unknown",
        ] {
            assert!(!caller_allowed(PAGE, WINDOW, true, command));
            assert!(!caller_allowed(PAGE, WINDOW, false, command));
            assert!(!caller_allowed("main", "main", false, command));
        }
        assert!(caller_allowed(
            PAGE,
            WINDOW,
            false,
            "article_capture_result"
        ));
        assert!(!caller_allowed(
            PAGE,
            "main",
            false,
            "article_capture_result"
        ));
        assert!(!caller_allowed(
            PROCESSOR,
            WINDOW,
            true,
            "load_document_revision"
        ));
        assert!(caller_allowed(
            WINDOW,
            WINDOW,
            true,
            "article_toolbar_presentation"
        ));
        assert!(!caller_allowed(
            PROCESSOR,
            WINDOW,
            true,
            "article_toolbar_presentation"
        ));
        assert!(!caller_allowed(
            "main",
            "main",
            true,
            "article_toolbar_presentation"
        ));
        assert!(!caller_allowed(
            WINDOW,
            WINDOW,
            true,
            "article_process_result"
        ));
    }
    #[test]
    fn navigation_accepts_only_web_urls_without_credentials() {
        for url in [
            "file:///tmp/a",
            "javascript:alert(1)",
            "ousia://open",
            "https://a:b@example.org",
            "not a url",
        ] {
            assert!(web_url(url).is_err());
        }
        assert!(web_url(" https://example.org/essay?q=x ").is_ok());
    }
}
