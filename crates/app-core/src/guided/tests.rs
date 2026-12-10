use super::*;
use crate::{
    conversation::{Cycle, Focus},
    document::GuidedDocument,
};
use context::{AnalysisCheckpoint, PreparedTurn, TurnContext};
use execution::{CompletedTurn, Executor};
use ousia_inference::*;
use serde_json::json;
use std::sync::Mutex;

const ID: &str = "00000000-0000-4000-8000-000000000001";
fn fixture() -> (GuidedConversation, GuidedDocument, AnalysisCheckpoint) {
    (
        GuidedConversation::new("doc", "epoch"),
        GuidedDocument::new("Idea".into(), "Café.\n\nConclusion.".into()),
        AnalysisCheckpoint {
            snapshot_id: "epoch".into(),
            source_text: "Earlier draft.".into(),
            document_analysis: json!({"summary":"Summary","coherence":"Coherence","cohesion":"Cohesion","tensions":[]}),
            overview: Some("Overview".into()),
            findings: vec![],
            evidence: json!({}),
        },
    )
}
fn prepared(
    state: &GuidedConversation,
    doc: &GuidedDocument,
    checkpoint: &AnalysisCheckpoint,
) -> PreparedTurn {
    let mut cycle = Cycle::new(&state.document_id, &state.snapshot_id);
    for m in state
        .messages
        .iter()
        .filter(|m| m.snapshot_id == state.snapshot_id && m.origin == "analysis_update")
    {
        cycle
            .opening(Focus::guided(&state.id), &m.id, &m.text)
            .unwrap();
    }
    context::prepare(
        TurnContext {
            state,
            document: doc,
            checkpoint,
            cycle: &cycle,
            language: AppLanguage::En,
        },
        ID,
        " Keep the opening. ",
    )
    .unwrap()
}
fn raw() -> String {
    json!({"message":"Keep the opening.","references":[],"edits":[],"moves":[]}).to_string()
}
fn completed(p: &PreparedTurn) -> CompletedTurn {
    let (reply, after, references) = edits::parse_reply(&raw(), &p.document).unwrap();
    CompletedTurn {
        reply,
        after,
        references,
        provenance: InferenceProvenance {
            provider: InferenceProviderId::OpenAi,
            model: "fixture".into(),
        },
        repaired: false,
        response: ConversationTurnResponse {
            text: raw(),
            provider_thread_id: Some("thread".into()),
            retired_provider_thread_id: None,
        },
    }
}

#[test]
fn canonical_document_and_message_contract() {
    let (mut s, d, c) = fixture();
    assert_eq!(d.revision, "bbaa072b80a2230e48d958d0390c384306ca8436");
    publication::store_opening(
        &mut s,
        "epoch",
        "Opening",
        &InferenceProvenance {
            provider: ousia_inference::InferenceProviderId::OpenAi,
            model: "test-model".into(),
        },
        AppLanguage::En,
        "2026-10-06T00:00:00.000Z",
    )
    .unwrap();
    let original = serde_json::to_value(&s).unwrap();
    let restored: GuidedConversation = serde_json::from_value(original.clone()).unwrap();
    assert_eq!(serde_json::to_value(restored).unwrap(), original);
    let mut old_shape = original.clone();
    old_shape["messages"][0]["timestamp"] = json!(123);
    assert!(serde_json::from_value::<GuidedConversation>(old_shape).is_err());
    let mut missing_contract_field = original;
    missing_contract_field
        .as_object_mut()
        .unwrap()
        .remove("revealedMessageIds");
    assert!(serde_json::from_value::<GuidedConversation>(missing_contract_field).is_err());
    let p = prepared(&s, &d, &c);
    assert_eq!(p.user_text, "Keep the opening.");
    assert!(p.request.seed_messages[0].content.contains("Opening"));
    assert_eq!(p.request.max_output_tokens, 4000);
}

#[test]
fn publication_is_idempotent_and_keeps_existing_ids() {
    let (s, d, c) = fixture();
    let p = prepared(&s, &d, &c);
    let done = completed(&p);
    let published = publication::apply(&s, &d, &p, &done, "now").unwrap();
    assert_eq!(published.conversation.id, s.id);
    assert_eq!(published.conversation.messages[0].id, ID);

    let repeated = publication::apply(&published.conversation, &d, &p, &done, "later").unwrap();
    assert!(repeated.duplicate);
    assert_eq!(repeated.conversation.messages.len(), 2);
}

#[test]
fn changed_snapshot_rejects_publication_and_changed_document_marks_proposals_stale() {
    let (mut s, d, c) = fixture();
    let p = prepared(&s, &d, &c);
    let mut done = completed(&p);
    let changed=json!({"message":"Edit","references":[],"moves":[],"edits":[{"kind":"replace","paragraphId":"p1","expected":"Café.","replacement":"Tea."}]}).to_string();
    (done.reply, done.after, done.references) = edits::parse_reply(&changed, &d).unwrap();
    let current = GuidedDocument::new("Idea".into(), "Manual change.".into());
    let result = publication::apply(&s, &current, &p, &done, "now").unwrap();
    assert_eq!(
        result.conversation.proposals[0].status,
        ProposalStatus::Stale
    );
    assert_eq!(current.content, "Manual change.");
    s.snapshot_id = "new".into();
    assert!(publication::apply(&s, &current, &p, &done, "now").is_err());
}

#[test]
fn input_validation_retains_full_context_for_codex() {
    let (s, d, c) = fixture();
    let make = |input: &str, size: usize| {
        let cycle = Cycle::new(&s.document_id, &s.snapshot_id);
        let mut c = c.clone();
        c.source_text = "x".repeat(size);
        context::prepare(
            TurnContext {
                state: &s,
                document: &d,
                checkpoint: &c,
                cycle: &cycle,
                language: AppLanguage::En,
            },
            ID,
            input,
        )
    };
    assert!(make(&"x".repeat(8001), 0).is_err());
    assert!(make("ok", 300_000).is_ok());
}

struct Fake {
    responses: Mutex<Vec<String>>,
    requests: Mutex<Vec<TurnRequest>>,
    retired: Mutex<Vec<String>>,
    cancel: Option<Cancellation>,
}
impl Executor for Fake {
    fn provenance(&self) -> InferenceProvenance {
        InferenceProvenance {
            provider: ousia_inference::InferenceProviderId::OpenAi,
            model: "test-model".into(),
        }
    }
    async fn complete(&self, r: TurnRequest) -> anyhow::Result<TurnResponse> {
        self.requests.lock().unwrap().push(r);
        Ok(TurnResponse {
            text: self.responses.lock().unwrap().remove(0),
        })
    }
    async fn complete_conversation(
        &self,
        _: ConversationTurnRequest,
    ) -> anyhow::Result<ConversationTurnResponse> {
        if let Some(c) = &self.cancel {
            c.cancel();
        }
        Ok(ConversationTurnResponse {
            text: self.responses.lock().unwrap().remove(0),
            provider_thread_id: Some("thread".into()),
            retired_provider_thread_id: Some("old".into()),
        })
    }
    async fn retire(&self, id: &str) -> anyhow::Result<()> {
        self.retired.lock().unwrap().push(id.into());
        Ok(())
    }
}
fn fake(responses: Vec<String>) -> Fake {
    Fake {
        responses: Mutex::new(responses),
        requests: Mutex::new(vec![]),
        retired: Mutex::new(vec![]),
        cancel: None,
    }
}

#[test]
fn repairs_once_with_original_context_and_retires_divergent_thread() {
    ousia_inference::async_runtime().unwrap().block_on(async {
        let (s, d, c) = fixture();
        let p = prepared(&s, &d, &c);
        let e = fake(vec!["invalid".into(), raw()]);
        let result = execution::generate(&e, &p, &Cancellation::default())
            .await
            .unwrap();
        assert!(result.repaired);
        assert!(publication::apply(&s, &d, &p, &result, "now").is_ok());
        assert_eq!(e.requests.lock().unwrap().len(), 1);
        assert_eq!(
            e.requests.lock().unwrap()[0].instructions,
            p.request.instructions
        );
        assert!(e.requests.lock().unwrap()[0]
            .messages
            .last()
            .unwrap()
            .content
            .starts_with("Repair this response once."));
        execution::finish(&e, &result, true).await;
        assert_eq!(*e.retired.lock().unwrap(), vec!["thread", "old"]);
        let e = fake(vec!["invalid".into(), "still invalid".into()]);
        assert!(execution::generate(&e, &p, &Cancellation::default())
            .await
            .is_err());
        assert_eq!(e.requests.lock().unwrap().len(), 1);
    });
}

#[test]
fn cancellation_and_failed_publication_retire_uncommitted_threads() {
    ousia_inference::async_runtime().unwrap().block_on(async {
        let (s, d, c) = fixture();
        let p = prepared(&s, &d, &c);
        let cancel = Cancellation::default();
        let mut e = fake(vec![raw()]);
        e.cancel = Some(cancel.clone());
        assert!(execution::generate(&e, &p, &cancel).await.is_err());
        assert_eq!(*e.retired.lock().unwrap(), vec!["thread"]);
        let mut published = false;
        assert!(cancel
            .publish(|| {
                published = true;
                Ok(())
            })
            .is_err());
        assert!(!published);
        let e = fake(vec![raw()]);
        let result = execution::generate(&e, &p, &Cancellation::default())
            .await
            .unwrap();
        execution::finish(&e, &result, false).await;
        assert_eq!(*e.retired.lock().unwrap(), vec!["thread"]);
    });
}
