use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

pub const CAPTURE_LIMIT: usize = 4_000_000;
pub const PROCESS_LIMIT: usize = 2_000_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractedArticle {
    pub title: String,
    pub original_title: String,
    pub markdown: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewState {
    pub url: String,
    pub phase: &'static str,
    pub error: Option<String>,
    pub language: String,
    pub native_controls: bool,
}

pub struct Session {
    pub id: String,
    pub view: ViewState,
    pub generation: u64,
    pub pending: Option<(String, u64, Instant)>,
    pub started: Instant,
    pub navigation_started: Instant,
    pub processor_ready: bool,
    pub toolbar_has_error: bool,
}

impl Session {
    pub fn new(url: String, language: String) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            generation: 0,
            pending: None,
            started: Instant::now(),
            navigation_started: Instant::now(),
            processor_ready: false,
            toolbar_has_error: false,
            view: ViewState {
                url,
                phase: "loading",
                error: None,
                language,
                native_controls: cfg!(target_os = "macos"),
            },
        }
    }
    pub fn navigate(&mut self, url: String) {
        if self.view.phase == "saved" {
            return;
        }
        self.generation += 1;
        self.navigation_started = Instant::now();
        self.pending = None;
        self.view.url = url;
        self.view.phase = "loading";
        self.view.error = None;
    }
    pub fn begin(&mut self) -> Result<String, String> {
        if self.view.phase != "browsing" || !self.processor_ready {
            return Err("import.notReady".into());
        }
        let ticket = uuid::Uuid::new_v4().to_string();
        self.pending = Some((ticket.clone(), self.generation, Instant::now()));
        self.view.phase = "capturing";
        self.view.error = None;
        Ok(ticket)
    }
    pub fn accepts(&self, ticket: &str, phase: &str) -> bool {
        self.view.phase == phase
            && self.pending.as_ref().is_some_and(|(t, generation, at)| {
                t == ticket
                    && *generation == self.generation
                    && at.elapsed() < Duration::from_secs(20)
            })
    }
    pub fn fail(&mut self, error: &str) {
        self.pending = None;
        self.view.error = Some(error.into());
        self.view.phase = "browsing";
    }
    pub fn complete(
        &mut self,
        ticket: &str,
        article: Option<ExtractedArticle>,
        error: Option<&str>,
        publish: impl FnOnce(&Self, &ExtractedArticle) -> Result<(), ()>,
    ) -> Result<bool, String> {
        if !self.accepts(ticket, "processing") {
            return Err("import.staleCapture".into());
        }
        let article = article.filter(|a| {
            error.is_none()
                && !a.markdown.trim().is_empty()
                && a.markdown.len() <= PROCESS_LIMIT
                && a.original_title.len() <= 8192
                && a.title.chars().count() <= 80
        });
        let Some(article) = article else {
            self.fail(match error {
                Some("import.noArticle") => "import.noArticle",
                Some("import.resourceLimit") => "import.resourceLimit",
                _ => "import.failed",
            });
            return Ok(false);
        };
        // The caller holds the session lock: cancel/navigation cannot race publication.
        if publish(self, &article).is_err() {
            self.fail("import.saveFailed");
            return Ok(false);
        }
        self.pending = None;
        self.view.phase = "saved";
        Ok(true)
    }
    pub fn tick(&mut self) -> bool {
        if self.view.phase == "loading"
            && self.navigation_started.elapsed() > Duration::from_secs(30)
        {
            self.fail("import.notReady");
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|(_, _, at)| at.elapsed() > Duration::from_secs(20))
        {
            self.fail("import.timeout");
        }
        self.started.elapsed() > Duration::from_secs(30 * 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn article() -> ExtractedArticle {
        ExtractedArticle {
            title: "Essay".into(),
            original_title: "Essay".into(),
            markdown: "Imported text".into(),
        }
    }
    fn processing() -> (Session, String) {
        let mut session = Session::new("https://example.org/essay".into(), "en".into());
        session.processor_ready = true;
        session.view.phase = "browsing";
        let ticket = session.begin().unwrap();
        session.view.phase = "processing";
        (session, ticket)
    }
    #[test]
    fn accepted_capture_publishes_once_without_another_confirmation() {
        let (mut session, ticket) = processing();
        assert!(session
            .complete(&ticket, Some(article()), None, |s, a| {
                assert_eq!(s.view.url, "https://example.org/essay");
                assert_eq!(a.title, "Essay");
                Ok(())
            })
            .unwrap());
        assert_eq!(session.view.phase, "saved");
        assert!(session.pending.is_none());
        assert!(session
            .complete(&ticket, Some(article()), None, |_, _| panic!(
                "duplicate save"
            ))
            .is_err());
        assert!(session.begin().is_err());
    }
    #[test]
    fn save_failure_keeps_browser_retryable_with_a_fresh_ticket() {
        let (mut session, ticket) = processing();
        assert!(!session
            .complete(&ticket, Some(article()), None, |_, _| Err(()))
            .unwrap());
        assert_eq!(session.view.phase, "browsing");
        assert_eq!(session.view.error.as_deref(), Some("import.saveFailed"));
        assert!(session
            .complete(&ticket, Some(article()), None, |_, _| panic!("stale retry"))
            .is_err());
        let fresh = session.begin().unwrap();
        assert_ne!(fresh, ticket);
        session.view.phase = "processing";
        assert!(session
            .complete(&fresh, Some(article()), None, |_, _| Ok(()))
            .unwrap());
    }
    #[test]
    fn invalidated_and_expired_results_cannot_publish() {
        for reason in ["navigation", "cancel", "timeout", "forged"] {
            let (mut session, ticket) = processing();
            match reason {
                "navigation" => session.navigate("https://example.org/other".into()),
                "cancel" => session.pending = None,
                "timeout" => {
                    session.pending.as_mut().unwrap().2 = Instant::now() - Duration::from_secs(25)
                }
                _ => {}
            }
            let ticket = if reason == "forged" { "wrong" } else { &ticket };
            assert!(session
                .complete(ticket, Some(article()), None, |_, _| panic!(
                    "invalid publication"
                ))
                .is_err());
        }
    }
    #[test]
    fn extraction_failures_and_unbounded_results_never_publish() {
        let mut empty = article();
        empty.markdown.clear();
        let mut long_title = article();
        long_title.title = "x".repeat(81);
        let mut long_body = article();
        long_body.markdown = "x".repeat(PROCESS_LIMIT + 1);
        let mut long_original = article();
        long_original.original_title = "x".repeat(8193);
        for result in [
            None,
            Some(empty),
            Some(long_title),
            Some(long_body),
            Some(long_original),
        ] {
            let (mut session, ticket) = processing();
            assert!(!session
                .complete(&ticket, result, None, |_, _| panic!("invalid article"))
                .unwrap());
            assert_eq!(session.view.phase, "browsing");
        }
        let (mut session, ticket) = processing();
        assert!(!session
            .complete(
                &ticket,
                Some(article()),
                Some("import.noArticle"),
                |_, _| panic!("failed extraction")
            )
            .unwrap());
        assert_eq!(session.view.error.as_deref(), Some("import.noArticle"));
    }
    #[test]
    fn captures_are_single_use_and_bound_to_navigation_and_deadline() {
        let mut s = Session::new("https://example.org".into(), "en".into());
        assert!(s.begin().is_err());
        s.processor_ready = true;
        s.view.phase = "browsing";
        let ticket = s.begin().unwrap();
        assert!(!s.accepts("forged", "capturing"));
        assert!(s.accepts(&ticket, "capturing"));
        assert!(s.begin().is_err());
        s.view.phase = "processing";
        assert!(!s.accepts(&ticket, "capturing"));
        s.navigate("https://example.org/next".into());
        assert!(!s.accepts(&ticket, "processing"));
        s.view.phase = "browsing";
        let ticket = s.begin().unwrap();
        s.pending.as_mut().unwrap().2 = Instant::now() - Duration::from_secs(25);
        assert!(!s.accepts(&ticket, "capturing"));
        s.tick();
        assert_eq!(s.view.error.as_deref(), Some("import.timeout"));
    }
}
