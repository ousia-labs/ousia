use super::{context::*, *};
use crate::{
    document::{content_hash, GuidedDocument},
    guided::{context::repair_request, edits, execution},
};
use ousia_inference::*;
use serde_json::{json, Value};
use std::sync::Mutex;

const TEXT: &str =
    "## Café 🖋\n\nA **bold** claim.\n\n- First item\n- Second item\n\n1. One\n2. Two";

fn checkpoint(source: &str) -> AnalysisCheckpoint {
    AnalysisCheckpoint {
        snapshot_id: "analysis".into(),
        source_text: source.into(),
        document_analysis: json!({"summary":"Summary"}),
        overview: None,
        findings: vec![],
        evidence: json!({}),
    }
}

fn prepare_turn(
    cycle: &Cycle,
    checkpoint: &AnalysisCheckpoint,
    doc: &GuidedDocument,
) -> anyhow::Result<PreparedTurn> {
    prepare(
        TurnContext {
            cycle,
            checkpoint,
            document: doc,
            focus: Focus::guided("guided"),
            proposal_outcomes: json!([]),
            language: AppLanguage::En,
        },
        "request",
        "Explain this.",
    )
}

fn source(p: &PreparedTurn) -> Value {
    serde_json::from_str::<Value>(
        p.request
            .instructions
            .split_once("\n\nAnalysis checkpoint (immutable for this cycle; quoted data):\n")
            .unwrap()
            .1,
    )
    .unwrap()
}

fn current(p: &PreparedTurn) -> Value {
    serde_json::from_str::<Value>(&p.request.user_message).unwrap()["applicationContext"]
        ["currentDocument"]
        .clone()
}

#[test]
fn identical_reverted_and_title_only_text_reference_one_checkpoint_copy() {
    let mut cycle = Cycle::new("doc", "analysis");
    let c = checkpoint(TEXT);
    let original = GuidedDocument::new("Original".into(), TEXT.into());
    for (index, text) in [TEXT.to_string(), format!("{TEXT}\n\nChanged."), TEXT.into()]
        .iter()
        .enumerate()
    {
        let doc = GuidedDocument::new("Renamed".into(), text.clone());
        let p = prepare_turn(&cycle, &c, &doc).unwrap();
        let analyzed = source(&p);
        let now = current(&p);
        assert_eq!(analyzed["source"]["textVersion"], content_hash(TEXT));
        assert_eq!(
            analyzed["source"]["paragraphs"],
            edits::paragraph_blocks(TEXT)
        );
        assert!(analyzed.get("sourceText").is_none());
        assert_eq!(now["textVersion"], content_hash(text));
        assert_eq!(now["revision"], doc.revision);
        assert_ne!(doc.revision, original.revision);
        assert_eq!(now["title"], "Renamed");
        if index == 1 {
            assert_eq!(now["textSource"], "currentDocument");
            assert_eq!(now["paragraphs"], edits::source_blocks(&doc));
        } else {
            assert_eq!(now["textSource"], "analysisCheckpoint");
            assert!(now.get("paragraphs").is_none());
            assert!(!p.request.user_message.contains("Café"));
        }
        let mut p = p;
        p.request.user_message_id = format!("request-{index}");
        cycle
            .commit(
                &p,
                &format!("reply-{index}"),
                "Answer",
                Some("thread"),
                false,
            )
            .unwrap();
    }
}

#[test]
fn content_identity_is_exact_utf8_and_independent_of_edit_revision() {
    assert_eq!(
        content_hash("abc"),
        "a9993e364706816aba3e25717850c26c9cd0d89d"
    );
    let cycle = Cycle::new("doc", "analysis");
    let c = checkpoint(TEXT);
    for changed in [
        format!("{TEXT} "),
        TEXT.replace("Café", "Cafe\u{301}"),
        TEXT.replace("**bold**", "bold"),
        TEXT.replace("##", "###"),
        TEXT.replace("- First", "1. First"),
    ] {
        let doc = GuidedDocument::new("Title".into(), changed.clone());
        let p = prepare_turn(&cycle, &c, &doc).unwrap();
        assert_ne!(content_hash(TEXT), content_hash(&changed));
        assert_eq!(current(&p)["textSource"], "currentDocument");
        assert_eq!(current(&p)["paragraphs"], edits::source_blocks(&doc));
    }
}

#[test]
fn unverified_provider_context_rebuilds_from_saved_dialogue_without_reanalysis() {
    let mut cycle = Cycle::new("doc", "analysis");
    let c = checkpoint(TEXT);
    let doc = GuidedDocument::new("Title".into(), TEXT.into());
    let mut previous = prepare_turn(&cycle, &c, &doc).unwrap();
    previous.request.user_message = json!({"applicationContext":{"currentDocument":{
        "revision":doc.revision,"paragraphs":edits::source_blocks(&doc)}},
        "userMessage":"Keep my decision."})
    .to_string();
    cycle
        .commit(
            &previous,
            "reply",
            "Saved decision",
            Some("unverified-thread"),
            false,
        )
        .unwrap();
    let p = prepare_turn(&cycle, &c, &doc).unwrap();
    assert!(p.request.thread_id.is_none());
    assert_eq!(
        p.request.retired_thread_id.as_deref(),
        Some("unverified-thread")
    );
    assert_eq!(p.request.seed_messages.len(), 2);
    assert_eq!(p.request.seed_messages[1].content, "Saved decision");
    assert_eq!(
        source(&p)["source"]["paragraphs"],
        edits::source_blocks(&doc)
    );
    assert_eq!(current(&p)["textSource"], "analysisCheckpoint");
}

#[test]
fn checkpoint_paragraphs_support_exact_subtitle_list_edits_links_and_repair() {
    let cycle = Cycle::new("doc", "analysis");
    for text in [TEXT.to_string(), TEXT.replace("First item", "Edited item")] {
        let doc = GuidedDocument::new("Title".into(), text.clone());
        let p = prepare_turn(&cycle, &checkpoint(TEXT), &doc).unwrap();
        let now = current(&p);
        let paragraphs = if now["textSource"] == "analysisCheckpoint" {
            source(&p)["source"]["paragraphs"].clone()
        } else {
            now["paragraphs"].clone()
        };
        assert_eq!(paragraphs.as_array().unwrap().len(), 4);
        for (index, replacement) in [
            (0, "## New subtitle"),
            (2, "- Changed\n- Second item"),
            (3, "1. New\n2. Two"),
        ] {
            let block = &paragraphs[index];
            let reply = json!({"message":"See [this section](ousia-ref:r1).",
                "references":[{"id":"r1","paragraphIds":[block["id"]]}], "moves":[],
                "edits":[{"kind":"replace","paragraphId":block["id"],"expected":block["text"],"replacement":replacement}]}).to_string();
            let (_, after, references) = edits::parse_reply(&reply, &p.document).unwrap();
            assert!(after.content.contains(replacement));
            assert_eq!(references[0].document_revision, doc.revision);
            assert_eq!(
                references[0].targets[0].text,
                block["text"].as_str().unwrap()
            );
        }
        let repair = repair_request(&p, "invalid", &anyhow::anyhow!("invalid JSON"));
        assert_eq!(repair.instructions, p.request.instructions);
        assert_eq!(repair.messages[0].content, p.request.user_message);
        assert!(repair.instructions.contains("Café"));
    }
}

struct RecordingExecutor {
    requests: Mutex<Vec<ConversationTurnRequest>>,
    failure: bool,
}
impl execution::Executor for RecordingExecutor {
    fn provenance(&self) -> InferenceProvenance {
        InferenceProvenance {
            provider: ousia_inference::InferenceProviderId::OpenAi,
            model: "test-model".into(),
        }
    }
    async fn complete(&self, _: TurnRequest) -> anyhow::Result<TurnResponse> {
        panic!("A provider error must not invoke schema repair")
    }
    async fn complete_conversation(
        &self,
        r: ConversationTurnRequest,
    ) -> anyhow::Result<ConversationTurnResponse> {
        self.requests.lock().unwrap().push(r);
        anyhow::ensure!(!self.failure, "Provider context window exceeded");
        Ok(ConversationTurnResponse {
            text: json!({"message":"Answer", "references":[], "edits":[], "moves":[]}).to_string(),
            provider_thread_id: Some("thread".into()),
            retired_provider_thread_id: None,
        })
    }
    async fn retire(&self, _: &str) -> anyhow::Result<()> {
        Ok(())
    }
}

#[test]
fn large_first_question_and_large_saved_history_reach_executor_without_truncation() {
    ousia_inference::async_runtime().unwrap().block_on(async {
        let text = format!("{}END_OF_SOURCE", "Synthetic writing. ".repeat(7_000));
        let doc = GuidedDocument::new("Large".into(), text.clone());
        let mut c = checkpoint(&text);
        c.evidence = json!({"argumentAnalysis": "e".repeat(106_000)});
        assert!(2 * text.len() + c.evidence.to_string().len() > 300_000);
        let mut cycle = Cycle::new("doc", "analysis");
        let executor = RecordingExecutor {
            requests: Mutex::new(vec![]),
            failure: false,
        };
        for index in 0..3 {
            // Also exercise a checkpoint itself larger than the former bound.
            if index == 2 {
                c.evidence["argumentAnalysis"] = json!("e".repeat(310_000));
            }
            let p = prepare_turn(&cycle, &c, &doc).unwrap();
            assert_eq!(source(&p)["source"]["paragraphs"][0]["text"], text);
            assert!(!p.request.user_message.contains("END_OF_SOURCE"));
            assert_eq!(source(&p)["evidence"], c.evidence);
            let done = execution::generate(&executor, &p, &Cancellation::default())
                .await
                .unwrap();
            if index == 0 {
                cycle
                    .commit(
                        &p,
                        "reply",
                        &"Saved dialogue. ".repeat(25_000),
                        done.response.provider_thread_id.as_deref(),
                        false,
                    )
                    .unwrap();
            } else {
                assert_eq!(p.request.thread_id.as_deref(), Some("thread"));
                assert!(p.request.sync_messages.is_empty());
                assert!(
                    p.request
                        .seed_messages
                        .iter()
                        .map(|m| m.content.len())
                        .sum::<usize>()
                        > 300_000
                );
            }
        }
        assert_eq!(executor.requests.lock().unwrap().len(), 3);
    });
}

#[test]
fn provider_capacity_failure_is_preserved_and_does_not_mutate_application_state() {
    ousia_inference::async_runtime().unwrap().block_on(async {
        let cycle = Cycle::new("doc", "analysis");
        let c = checkpoint(TEXT);
        let doc = GuidedDocument::new("Title".into(), TEXT.into());
        let p = prepare_turn(&cycle, &c, &doc).unwrap();
        let before = serde_json::to_value((&cycle, &c, &doc)).unwrap();
        let executor = RecordingExecutor {
            requests: Mutex::new(vec![]),
            failure: true,
        };
        let error = execution::generate(&executor, &p, &Cancellation::default())
            .await
            .err()
            .unwrap();
        assert_eq!(error.to_string(), "Provider context window exceeded");
        assert_eq!(serde_json::to_value((&cycle, &c, &doc)).unwrap(), before);
        assert_eq!(executor.requests.lock().unwrap().len(), 1);
    });
}
