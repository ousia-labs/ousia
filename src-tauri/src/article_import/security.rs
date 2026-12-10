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
    let config = view.app_handle().config();
    let local = if cfg!(debug_assertions) && config.build.dev_url.is_some() {
        config
            .build
            .dev_url
            .as_ref()
            .is_some_and(|base| base.origin() == url.origin())
    } else {
        matches!(url.scheme(), "tauri" | "http" | "https")
            && matches!(url.host_str(), Some("localhost" | "tauri.localhost"))
            && (url.scheme() == "tauri" || url.host_str() == Some("tauri.localhost"))
    };
    let path_ok = match view.label() {
        "main" => matches!(url.path(), "/" | "/index.html"),
        WINDOW => url.path() == "/article-import.html",
        PROCESSOR => url.path() == "/article-process.html",
        PAGE => true,
        _ => false,
    };
    path_ok
        && caller_allowed(
            view.label(),
            view.window_ref().label(),
            local,
            invoke.message.command(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remote_views_have_only_the_capture_return_channel() {
        for command in [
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
