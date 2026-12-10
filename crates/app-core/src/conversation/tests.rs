use super::*;
use crate::document::GuidedDocument;
use context::{prepare, TurnContext};
use ousia_inference::AppLanguage;
use serde_json::{json, Value};

fn checkpoint(id: &str) -> AnalysisCheckpoint {
    AnalysisCheckpoint {
        snapshot_id: id.into(),
        source_text: format!("source-{id}"),
        document_analysis: json!({"finding":format!("analysis-{id}")}),
        overview: None,
        findings: vec![],
        evidence: json!({}),
    }
}
fn turn(cycle: &Cycle, focus: &str, request: &str, text: &str) -> PreparedTurn {
    prepare(
        TurnContext {
            cycle,
            document: &GuidedDocument::new("Title".into(), text.into()),
            checkpoint: &checkpoint(&cycle.snapshot_id),
            focus: Focus {
                id: focus.into(),
                kind: match focus {
                    "guided" => "guided",
                    "coherence" => "perspective",
                    _ => "feedback",
                }
                .into(),
                key: focus.into(),
            },
            proposal_outcomes: json!([]),
            language: AppLanguage::De,
        },
        request,
        "Keep my decision",
    )
    .unwrap()
}

#[test]
fn modes_and_markers_share_one_ordered_cycle_and_refresh_turn_state() {
    let mut cycle = Cycle::new("doc", "a");
    for (index, focus) in ["marker-a", "marker-b", "coherence", "guided"]
        .iter()
        .enumerate()
    {
        let p = turn(
            &cycle,
            focus,
            &format!("request-{index}"),
            &format!("draft-{index}"),
        );
        assert_eq!(
            p.request.thread_id.as_deref(),
            if index == 0 { None } else { Some("one-thread") }
        );
        assert_eq!(p.request.seed_messages.len(), index * 2);
        if index > 0 {
            assert!(p.request.sync_messages.is_empty());
        }
        let current: Value = serde_json::from_str(&p.request.user_message).unwrap();
        assert_eq!(current["applicationContext"]["focus"]["id"], *focus);
        assert_eq!(current["applicationContext"]["focus"]["kind"], p.focus.kind);
        assert_eq!(current["applicationContext"]["responseLanguage"], "German");
        assert!(p.request.user_message.contains(&format!("draft-{index}")));
        assert!(p.request.instructions.contains("source-a"));
        assert!(cycle
            .commit(
                &p,
                &format!("reply-{index}"),
                "Answer",
                Some("one-thread"),
                false
            )
            .unwrap());
        assert!(!cycle
            .commit(
                &p,
                &format!("reply-{index}"),
                "Answer",
                Some("one-thread"),
                false
            )
            .unwrap());
    }
    assert_eq!(
        cycle
            .messages
            .iter()
            .map(|m| m.focus.id.as_str())
            .collect::<Vec<_>>(),
        vec![
            "marker-a",
            "marker-a",
            "marker-b",
            "marker-b",
            "coherence",
            "coherence",
            "guided",
            "guided"
        ]
    );
    let restored: Cycle = serde_json::from_str(&serde_json::to_string(&cycle).unwrap()).unwrap();
    assert_eq!(restored, cycle);
}

#[test]
fn new_analysis_retires_thread_and_excludes_old_dialogue_and_source() {
    let mut cycle = Cycle::new("doc", "a");
    let p = turn(&cycle, "guided", "old-user", "old-draft");
    cycle
        .commit(&p, "old-reply", "old-decision", Some("old-thread"), false)
        .unwrap();
    cycle.begin("b");
    let p = turn(&cycle, "guided", "new-user", "current-draft");
    assert!(p.request.thread_id.is_none());
    assert_eq!(p.request.retired_thread_id.as_deref(), Some("old-thread"));
    assert!(p.request.seed_messages.is_empty());
    assert!(p.request.canonical_user_message_ids.is_empty());
    assert!(p.request.instructions.contains("analysis-b"));
    assert!(!p.request.instructions.contains("analysis-a"));
    assert!(!p.request.user_message.contains("old-draft"));
    cycle
        .commit(&p, "new-reply", "new-decision", Some("new-thread"), false)
        .unwrap();
    assert_eq!(cycle.binding.as_ref().unwrap().snapshot_id, "b");
}

#[test]
fn concurrent_and_late_turns_cannot_reorder_or_cross_document_boundaries() {
    let mut cycle = Cycle::new("doc", "a");
    let first = turn(&cycle, "a", "first", "A");
    let second = turn(&cycle, "b", "second", "A");
    cycle
        .commit(&first, "reply", "A", Some("thread"), false)
        .unwrap();
    assert!(cycle
        .commit(&second, "reply2", "B", Some("thread"), false)
        .is_err());
    let mut wrong_focus = first.clone();
    wrong_focus.focus.id = "other".into();
    assert!(cycle
        .commit(&wrong_focus, "reply", "A", Some("thread"), false)
        .is_err());
    assert!(Cycle::new("sibling", "a")
        .commit(&first, "reply", "A", Some("thread"), false)
        .is_err());
    cycle.begin("b");
    assert!(cycle
        .commit(&second, "reply2", "B", Some("thread"), false)
        .is_err());
}

#[test]
fn opening_is_attributed_idempotent_and_repair_does_not_bind_invalid_thread() {
    let mut cycle = Cycle::new("doc", "a");
    for _ in 0..2 {
        cycle
            .opening(Focus::guided("guided"), "opening:a", "What matters?")
            .unwrap();
    }
    assert_eq!(cycle.messages.len(), 1);
    let p = turn(&cycle, "guided", "user", "A");
    assert!(p.request.seed_messages[0].content.contains("guided"));
    cycle
        .commit(&p, "reply", "Fixed", Some("invalid-thread"), true)
        .unwrap();
    assert!(cycle.binding.is_none());
    cycle.begin("b");
    assert!(cycle.messages.is_empty());
}
