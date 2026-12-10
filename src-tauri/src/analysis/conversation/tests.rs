use super::*;
use crate::analysis::types::{
    AnalysisLayer, CauseLens, DocumentFeedbackKind, FeedbackAnchor, FeedbackScope, FeedbackStatus,
};
use crate::document::types::{ParagraphReference, ParagraphReferenceTarget};
use crate::storage::db;

fn state_with_messages(count: usize) -> AnalysisConversationState {
    AnalysisConversationState {
        id: "conversation".to_string(),
        document_id: "document".to_string(),
        snapshot_id: "snapshot".to_string(),
        context: AnalysisConversationContext::Perspective {
            perspective: AnalysisPerspective::Coherence,
        },
        messages: (0..count)
            .map(|index| AnalysisConversationMessage {
                id: format!("message-{index}"),
                role: if index % 2 == 0 { "user" } else { "assistant" }.to_string(),
                origin: AnalysisConversationMessageOrigin::ConversationTurn,
                text: format!("message-{index}"),
                references: Vec::new(),
                source_excerpt: None,
                timestamp: index.to_string(),
                snapshot_id: "snapshot".to_string(),
                draft_hash: None,
                provenance: None,
                language: None,
            })
            .collect(),
        revealed_message_ids: Vec::new(),
        created_at: "created".to_string(),
        updated_at: "updated".to_string(),
    }
}

fn opening_message() -> AnalysisConversationMessage {
    AnalysisConversationMessage {
        id: new_message_id(),
        role: "assistant".to_string(),
        origin: AnalysisConversationMessageOrigin::AnalysisFeedback,
        text: "Opening feedback".to_string(),
        references: Vec::new(),
        source_excerpt: None,
        timestamp: "analysis-created".to_string(),
        snapshot_id: "snapshot".to_string(),
        draft_hash: Some("hash".to_string()),
        provenance: None,
        language: Some(AppLanguage::En),
    }
}

fn paragraph_reference() -> ParagraphReference {
    ParagraphReference {
        id: "r1".to_string(),
        document_revision: "revision".to_string(),
        targets: vec![ParagraphReferenceTarget {
            paragraph_id: "p2".to_string(),
            paragraph_index: 1,
            text: "Second paragraph.".to_string(),
        }],
    }
}

#[test]
fn paragraph_references_survive_conversation_persistence() -> Result<()> {
    let mut state = state_with_messages(1);
    state.messages[0].references = vec![paragraph_reference()];

    let restored = parse_persisted_state(&persisted_state_json(&state)?)?;

    assert_eq!(restored.messages[0].references, vec![paragraph_reference()]);
    Ok(())
}

#[test]
fn context_identity_uses_feedback_id() {
    let context = AnalysisConversationContext::Feedback {
        feedback_id: "feedback-1".to_string(),
    };
    assert_eq!(context.kind(), "feedback");
    assert_eq!(context.key(), "feedback-1");
}

#[test]
fn cause_opening_has_no_source_excerpt_or_consequence() -> Result<()> {
    let item = FeedbackItem {
        id: "feedback".to_string(),
        snapshot_id: "snapshot".to_string(),
        scope: FeedbackScope::Text,
        layer: AnalysisLayer::Cause,
        document_kind: None,
        argument_kind: None,
        expression_kind: None,
        cause: Some(CauseLens::Why),
        finding: "The intended outcome is unclear.".to_string(),
        explanation: "The reader cannot judge whether the proposal succeeds.".to_string(),
        question: Some("What outcome is the draft trying to establish?".to_string()),
        risk: None,
        verification_mode: None,
        rank: 1,
        status: FeedbackStatus::Active,
        anchor: Some(FeedbackAnchor {
            start: 0,
            end: 11,
            quote: "First line\nSecond line".to_string(),
            prefix: String::new(),
            suffix: String::new(),
            paragraph_index: 0,
        }),
        dependencies: crate::analysis::types::FeedbackDependencies::default(),
        created_at: "created".to_string(),
        updated_at: "created".to_string(),
    };
    let text = feedback_opening_text(&item);
    assert!(!text.contains("> First line\n> Second line"));
    assert!(!text.contains("**Why this matters**"));
    assert!(text.contains("The intended outcome is unclear."));
    assert!(!text.contains("The reader cannot judge whether the proposal succeeds."));
    assert!(!text.contains("What outcome is the draft trying to establish?"));
    assert_eq!(feedback_source_excerpt(&item), None);
    Ok(())
}

#[test]
fn argument_opening_keeps_its_verified_source_excerpt_separate() -> Result<()> {
    let item = FeedbackItem {
        id: "argument".to_string(),
        snapshot_id: "snapshot".to_string(),
        scope: FeedbackScope::Text,
        layer: AnalysisLayer::Argument,
        document_kind: None,
        argument_kind: Some(crate::analysis::types::ArgumentFeedbackKind::ScopeLeap),
        expression_kind: None,
        cause: None,
        finding: "The draft treats timing as enough to prove causation, so the argument does not yet rule out another concurrent factor. What establishes that the reminders caused the decline rather than merely coinciding with it?".to_string(),
        explanation: String::new(),
        question: None,
        risk: None,
        verification_mode: None,
        rank: 1,
        status: FeedbackStatus::Active,
        anchor: Some(FeedbackAnchor {
            start: 0,
            end: 29,
            quote: "the reminders caused the decline".to_string(),
            prefix: String::new(),
            suffix: String::new(),
            paragraph_index: 0,
        }),
        dependencies: crate::analysis::types::FeedbackDependencies::default(),
        created_at: "created".to_string(),
        updated_at: "created".to_string(),
    };

    let text = feedback_opening_text(&item);
    assert!(!text.contains("> the reminders caused the decline"));
    assert_eq!(text, item.finding);
    assert_eq!(
        feedback_source_excerpt(&item).as_deref(),
        Some("the reminders caused the decline")
    );
    Ok(())
}

#[test]
fn expression_opening_does_not_repeat_its_paragraph_as_an_excerpt() {
    let item = FeedbackItem {
        id: "expression".to_string(),
        snapshot_id: "snapshot".to_string(),
        scope: FeedbackScope::Text,
        layer: AnalysisLayer::Expression,
        document_kind: None,
        argument_kind: None,
        expression_kind: Some(crate::analysis::types::ExpressionFeedbackKind::BuriedPoint),
        cause: None,
        finding: "The paragraph reaches its main point only in the final sentence.".to_string(),
        explanation: String::new(),
        question: None,
        risk: None,
        verification_mode: None,
        rank: 1,
        status: FeedbackStatus::Active,
        anchor: Some(FeedbackAnchor {
            start: 0,
            end: 16,
            quote: "A full paragraph.".to_string(),
            prefix: String::new(),
            suffix: String::new(),
            paragraph_index: 0,
        }),
        dependencies: crate::analysis::types::FeedbackDependencies::default(),
        created_at: "created".to_string(),
        updated_at: "created".to_string(),
    };

    assert_eq!(feedback_opening_text(&item), item.finding);
    assert_eq!(feedback_source_excerpt(&item), None);
}

#[test]
fn formats_document_feedback_as_an_independent_opening() {
    let item = FeedbackItem {
        id: "coherence".to_string(),
        snapshot_id: "snapshot".to_string(),
        scope: FeedbackScope::Document,
        layer: AnalysisLayer::Document,
        document_kind: Some(DocumentFeedbackKind::Coherence),
        argument_kind: None,
        expression_kind: None,
        cause: None,
        finding: "The conclusion follows from the stated reasons.".to_string(),
        explanation: "Coherence shows whether the argument forms a connected whole.".to_string(),
        question: None,
        risk: None,
        verification_mode: None,
        rank: 1,
        status: FeedbackStatus::Active,
        anchor: None,
        dependencies: crate::analysis::types::FeedbackDependencies::default(),
        created_at: "created".to_string(),
        updated_at: "created".to_string(),
    };

    assert_eq!(
        feedback_opening_text(&item),
        "The conclusion follows from the stated reasons."
    );
}

#[test]
fn conversation_identity_is_unique_and_cascades_with_document() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    db::init_schema(&conn)?;
    conn.execute(
        "INSERT INTO documents (id, title, created_at, updated_at) VALUES (?, ?, ?, ?)",
        params!["document", "Title", "created", "updated"],
    )?;
    conn.execute(
        r#"
        INSERT INTO analysis_snapshots (
          id, document_id, draft_hash, source_text, assessment_run_id,
          document_analysis_json, internal_analysis_json, inference_provider,
          inference_model, created_at
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
        params![
            "snapshot",
            "document",
            "hash",
            "source",
            "assessment",
            "{}",
            "{}",
            "local",
            "model",
            "created",
        ],
    )?;

    let perspective = AnalysisConversationContext::Perspective {
        perspective: AnalysisPerspective::Coherence,
    };
    let first = load_or_create_with_connection(
        &conn,
        "document",
        "snapshot",
        perspective.clone(),
        Some(opening_message()),
    )?;
    let second = load_or_create_with_connection(
        &conn,
        "document",
        "snapshot",
        perspective,
        Some(opening_message()),
    )?;
    assert_eq!(first.id, second.id);
    let argument_feedback = load_or_create_with_connection(
        &conn,
        "document",
        "snapshot",
        AnalysisConversationContext::Feedback {
            feedback_id: "argument-feedback".to_string(),
        },
        Some(opening_message()),
    )?;
    assert_eq!(argument_feedback.messages.len(), 1);
    assert_eq!(
        argument_feedback.messages[0].origin,
        AnalysisConversationMessageOrigin::AnalysisFeedback
    );
    let second_argument_feedback = load_or_create_with_connection(
        &conn,
        "document",
        "snapshot",
        AnalysisConversationContext::Feedback {
            feedback_id: "argument-feedback-2".to_string(),
        },
        Some(opening_message()),
    )?;
    assert_ne!(argument_feedback.id, second_argument_feedback.id);
    assert_eq!(second_argument_feedback.messages.len(), 1);
    assert_eq!(
        second_argument_feedback.messages[0].origin,
        AnalysisConversationMessageOrigin::AnalysisFeedback
    );
    let argument_message_id = &argument_feedback.messages[0].id;
    mark_message_revealed_with_connection(&conn, &argument_feedback.id, argument_message_id)?;
    mark_message_revealed_with_connection(&conn, &argument_feedback.id, argument_message_id)?;
    let reveal_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM analysis_conversation_message_reveals WHERE conversation_id = ?",
        [&argument_feedback.id],
        |row| row.get(0),
    )?;
    assert_eq!(reveal_count, 1);
    assert!(mark_message_revealed_with_connection(
        &conn,
        &second_argument_feedback.id,
        argument_message_id,
    )
    .is_err());
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM analysis_conversations", [], |row| {
        row.get(0)
    })?;
    assert_eq!(count, 3);

    conn.execute("DELETE FROM documents WHERE id = 'document'", [])?;
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM analysis_conversations", [], |row| {
        row.get(0)
    })?;
    assert_eq!(count, 0);
    let reveal_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM analysis_conversation_message_reveals",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(reveal_count, 0);
    Ok(())
}
