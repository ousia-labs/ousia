use super::*;

#[test]
fn edited_documents_keep_the_captured_analysis_and_report_real_freshness() {
    let id = "edited-during-analysis";
    let source = "Teams share notes because private notes slow decisions.\n\nAn original example.";
    let mut conn = test_connection(id);
    let mut captured = pending(id, source);
    captured.payload.overview = Some("Consider [the example](ousia-paragraph:paragraph-2).".into());
    conn.execute(
        "UPDATE documents SET title = 'New title' WHERE id = ?",
        [id],
    )
    .unwrap();
    persist_snapshot_with_connection(&mut conn, &captured).unwrap();
    for _ in 0..2 {
        let stored = load_selected_with_connection(&conn, id).unwrap().unwrap();
        assert_eq!(stored.snapshot.source_text, source);
        assert_eq!(stored.snapshot.source_title, "Draft");
        assert_eq!(stored.snapshot.draft_hash, paths::draft_hash(source));
        assert!(
            !public_snapshot(&stored, &paths::draft_hash("New writing."), "New title").is_current
        );
        assert!(!public_snapshot(&stored, &paths::draft_hash(source), "New title").is_current);
        assert!(public_snapshot(&stored, &paths::draft_hash(source), "Draft").is_current);
        let reference = &stored.snapshot.overview_references[0];
        assert_eq!(reference.document_revision, paths::draft_hash(source));
        assert_eq!(reference.targets[0].text, "An original example.");
        let title: String = conn
            .query_row("SELECT title FROM documents WHERE id = ?", [id], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(title, "New title");
    }
}

#[test]
fn publication_never_recreates_a_deleted_document() {
    let id = "deleted-during-analysis";
    let mut conn = test_connection(id);
    let captured = pending(
        id,
        "Teams share notes because private notes slow decisions.",
    );
    conn.execute("DELETE FROM documents WHERE id = ?", [id])
        .unwrap();
    assert!(persist_snapshot_with_connection(&mut conn, &captured).is_err());
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM analysis_snapshots", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(count, 0);
    assert!(load_selected_with_connection(&conn, id).unwrap().is_none());
}

#[test]
fn overview_reveal_survives_migration_and_reload_without_marking_new_snapshots() {
    use crate::analysis::persistence::mark_overview_revealed_with_connection;

    let document_id = "overview-reveal";
    let source = "Teams share notes because private notes slow decisions.";
    let mut conn = test_connection(document_id);
    let mut first = pending(document_id, source);
    first.payload.overview = Some("A summary.".into());
    persist_snapshot_with_connection(&mut conn, &first).unwrap();
    conn.execute_batch("ALTER TABLE analysis_snapshots DROP COLUMN overview_revealed")
        .unwrap();
    db::init_schema(&conn).unwrap();
    assert!(
        !load_selected_with_connection(&conn, document_id)
            .unwrap()
            .unwrap()
            .snapshot
            .overview_revealed
    );
    for _ in 0..2 {
        mark_overview_revealed_with_connection(&conn, document_id, &first.id).unwrap();
    }
    db::init_schema(&conn).unwrap();
    assert!(
        load_selected_with_connection(&conn, document_id)
            .unwrap()
            .unwrap()
            .snapshot
            .overview_revealed
    );
    assert!(mark_overview_revealed_with_connection(&conn, "another-document", &first.id).is_err());
    assert!(
        mark_overview_revealed_with_connection(&conn, document_id, "unknown-snapshot").is_err()
    );
    let mut next = pending(document_id, source);
    next.payload.overview = Some("Another summary.".into());
    persist_snapshot_with_connection(&mut conn, &next).unwrap();
    mark_overview_revealed_with_connection(&conn, document_id, &first.id).unwrap();
    assert!(
        !load_selected_with_connection(&conn, document_id)
            .unwrap()
            .unwrap()
            .snapshot
            .overview_revealed
    );
}

#[test]
fn overview_references_survive_reload_and_stay_bound_to_the_analyzed_source() {
    let document_id = "overview-links";
    let source = "Teams share notes because private notes slow decisions.\n\nA trial is planned.";
    let mut conn = test_connection(document_id);
    let mut snapshot = pending(document_id, source);
    let overview = "The proposal is concrete, but [a trial is still only planned](ousia-paragraph:paragraph-2).";
    snapshot.payload.overview = Some(overview.to_string());
    persist_snapshot_with_connection(&mut conn, &snapshot).unwrap();
    let stored = load_selected_with_connection(&conn, document_id)
        .unwrap()
        .unwrap();
    assert_eq!(stored.payload.overview.as_deref(), Some(overview));
    let public = public_snapshot(&stored, "edited-source-hash", "Draft");
    assert!(!public.is_current);
    assert_eq!(public.overview.as_deref(), Some(
        "The proposal is concrete, but [a trial is still only planned](ousia-ref:opening-ref-1)."
    ));
    let reference = &public.overview_references[0];
    assert_eq!(reference.document_revision, paths::draft_hash(source));
    assert_eq!(reference.targets[0].paragraph_index, 1);
    assert_eq!(reference.targets[0].text, "A trial is planned.");
    let reloaded = load_selected_with_connection(&conn, document_id)
        .unwrap()
        .unwrap();
    assert_eq!(
        reloaded.snapshot.overview_references,
        public.overview_references
    );
}

#[test]
fn plain_overviews_remain_compatible_and_bad_targets_cannot_be_published() {
    let document_id = "plain-overview";
    let source = "Teams share notes because private notes slow decisions.";
    let mut conn = test_connection(document_id);
    let mut first = pending(document_id, source);
    first.payload.overview = Some("A plain overview.".to_string());
    persist_snapshot_with_connection(&mut conn, &first).unwrap();
    let loaded = load_selected_with_connection(&conn, document_id)
        .unwrap()
        .unwrap();
    assert_eq!(
        loaded.snapshot.overview.as_deref(),
        Some("A plain overview.")
    );
    assert!(loaded.snapshot.overview_references.is_empty());
    let serialized = serde_json::to_value(&loaded.snapshot).unwrap();
    assert!(serialized.get("overviewReferences").is_none());
    let legacy: AnalysisSnapshot = serde_json::from_value(serialized).unwrap();
    assert!(legacy.overview_references.is_empty());

    let mut invalid = pending(document_id, source);
    invalid.payload.overview =
        Some("[An absent source passage](ousia-paragraph:paragraph-2)".into());
    assert!(persist_snapshot_with_connection(&mut conn, &invalid).is_err());
    assert_eq!(
        load_selected_with_connection(&conn, document_id)
            .unwrap()
            .unwrap()
            .snapshot
            .id,
        first.id
    );
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM analysis_snapshots", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn persists_selection_status_history_and_document_cascade() {
    let document_id = "document-1";
    let draft = "Teams share notes because private notes slow decisions.\n\nA trial will test whether shared notes reduce delays.";
    let mut conn = test_connection(document_id);
    let first = pending(document_id, draft);
    let first_feedback_id = first.feedback[0].item.id.clone();
    persist_snapshot_with_connection(&mut conn, &first).unwrap();
    let opening = concat!(
        "The proposal connects [private notes](ousia-paragraph:paragraph-1) with slow decisions, ",
        "making shared access a relevant response to the stated problem. That relationship is ",
        "internally consistent, although relevance alone does not establish that the change will work.\n\n",
        "[The planned trial](ousia-paragraph:paragraph-2) acknowledges the unresolved effect. ",
        "There is no contradiction between proposing a change and testing its outcome; the ",
        "uncertainty concerns whether the expected benefit will occur.\n\n",
        "Explaining what result would count against the proposal would make its evidential ",
        "commitment more explicit. This would sharpen the account rather than repair an ",
        "incompatibility between its claims."
    );
    let mut state = assessment_state(document_id, draft);
    state.global_fit.coherence = opening.to_string();
    let assessment = assessment_from_state(&state);
    let extraction = argument_extract::quality_gate_extraction(
        draft,
        &assessment,
        &integrated_candidate(draft, &assessment),
    )
    .unwrap();
    let mut second = build_pending_snapshot(
        document_id,
        draft,
        "assessment-detailed",
        first.provenance.clone(),
        &state,
        extraction,
        ExpressionAnalysis::empty(),
    )
    .unwrap();
    second.payload.source_title = "Draft".to_string();
    persist_snapshot_with_connection(&mut conn, &second).unwrap();
    let reloaded = load_selected_with_connection(&conn, document_id)
        .unwrap()
        .unwrap();
    assert_eq!(
        reloaded
            .snapshot
            .feedback_items
            .iter()
            .find(|item| { item.document_kind == Some(DocumentFeedbackKind::Coherence) })
            .unwrap()
            .finding,
        opening
    );
    let mut third = pending(document_id, draft);
    third.perspective_changes = PerspectiveChanges::all_unchanged();
    persist_snapshot_with_connection(&mut conn, &third).unwrap();

    let selected = load_selected_with_connection(&conn, document_id)
        .unwrap()
        .unwrap();
    let coherence_feedback = selected
        .snapshot
        .feedback_items
        .iter()
        .find(|item| item.document_kind == Some(DocumentFeedbackKind::Coherence))
        .unwrap();
    assert_eq!(coherence_feedback.layer, AnalysisLayer::Document);
    assert_eq!(coherence_feedback.scope, FeedbackScope::Document);
    assert!(coherence_feedback.question.is_none());
    assert_eq!(selected.snapshot.id, third.id);
    assert!(snapshot_matches(
        &selected,
        &paths::draft_hash(draft),
        "Draft"
    ));
    assert!(!snapshot_matches(&selected, "different-hash", "Draft"));
    assert!(!snapshot_matches(
        &selected,
        &paths::draft_hash(draft),
        "Renamed"
    ));
    let snapshot_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM analysis_snapshots", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(snapshot_count, 3);
    let perspective_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM analysis_conversations WHERE context_kind = 'perspective'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(perspective_count, 6);
    let coherence_state_json: String = conn
        .query_row(
            "SELECT state_json FROM analysis_conversations WHERE context_kind = 'perspective' AND context_key = 'coherence'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let coherence_state: crate::analysis::types::AnalysisConversationState =
        serde_json::from_str(&coherence_state_json).unwrap();
    assert_eq!(coherence_state.snapshot_id, third.id);
    assert_eq!(coherence_state.messages.len(), 3);
    assert_eq!(
        coherence_state.messages[0].origin,
        crate::analysis::types::AnalysisConversationMessageOrigin::AnalysisFeedback
    );
    assert_eq!(
        coherence_state.messages[1].origin,
        crate::analysis::types::AnalysisConversationMessageOrigin::AnalysisUpdate
    );
    let detailed = &coherence_state.messages[1];
    assert_eq!(
        detailed.text,
        opening
            .replace("ousia-paragraph:paragraph-1", "ousia-ref:opening-ref-1")
            .replace("ousia-paragraph:paragraph-2", "ousia-ref:opening-ref-2")
    );
    assert_eq!(detailed.references.len(), 2);
    for (index, reference) in detailed.references.iter().enumerate() {
        assert_eq!(reference.document_revision, paths::draft_hash(draft));
        assert_eq!(reference.targets.len(), 1);
        assert_eq!(reference.targets[0].paragraph_index, index);
        assert_eq!(
            reference.targets[0].text,
            draft.split("\n\n").nth(index).unwrap()
        );
    }
    assert_eq!(
        coherence_state.messages[2].origin,
        crate::analysis::types::AnalysisConversationMessageOrigin::AnalysisUnchanged
    );
    assert_eq!(
        coherence_state.messages[2].text,
        "No material change in this perspective since the previous analysis."
    );
    assert!(coherence_state.messages[2].references.is_empty());
    assert_eq!(coherence_state.messages[0].snapshot_id, first.id);
    assert_eq!(coherence_state.messages[1].snapshot_id, second.id);
    assert_eq!(coherence_state.messages[2].snapshot_id, third.id);
    assert!(set_feedback_status_with_connection(
        &conn,
        &first_feedback_id,
        FeedbackStatus::Dismissed,
    )
    .is_err());

    let feedback_id = selected
        .snapshot
        .feedback_items
        .iter()
        .find(|item| item.layer == AnalysisLayer::Argument)
        .unwrap()
        .id
        .clone();
    assert_eq!(
        selected
            .snapshot
            .feedback_items
            .iter()
            .find(|item| item.id == feedback_id)
            .unwrap()
            .argument_kind,
        Some(ArgumentFeedbackKind::MissingPremise)
    );
    assert_eq!(
        resolve_conversation_context(
            &selected,
            AnalysisConversationContext::Feedback {
                feedback_id: feedback_id.clone(),
            },
        )
        .unwrap(),
        AnalysisConversationContext::Feedback {
            feedback_id: feedback_id.clone(),
        }
    );
    let independent_feedback_id = selected
        .snapshot
        .feedback_items
        .iter()
        .find(|item| item.layer == AnalysisLayer::Cause && item.cause == Some(CauseLens::What))
        .unwrap()
        .id
        .clone();
    assert_eq!(
        resolve_conversation_context(
            &selected,
            AnalysisConversationContext::Feedback {
                feedback_id: independent_feedback_id.clone(),
            },
        )
        .unwrap(),
        AnalysisConversationContext::Perspective {
            perspective: AnalysisPerspective::What,
        }
    );
    let checkpoint = conversation_checkpoint(&selected);
    assert_eq!(
        checkpoint.evidence["causeAssessments"]["what"]["lens"],
        "what"
    );
    let findings = &checkpoint.findings;
    assert_eq!(
        findings
            .iter()
            .find(|f| f["id"] == independent_feedback_id)
            .unwrap()["focusKey"],
        "what"
    );
    let related = findings
        .iter()
        .filter(|f| {
            f["dependencies"]["causeLenses"]
                .as_array()
                .is_some_and(|causes| causes.contains(&serde_json::json!("needs")))
        })
        .find(|f| f["argumentKind"] == "missing_premise")
        .unwrap();
    assert_eq!(related["layer"], "argument");
    assert!(checkpoint.evidence["argumentAnalysis"].is_object());
    let updated =
        set_feedback_status_with_connection(&conn, &feedback_id, FeedbackStatus::Resolved).unwrap();
    assert_eq!(updated.status, FeedbackStatus::Resolved);
    let reloaded = load_selected_with_connection(&conn, document_id)
        .unwrap()
        .unwrap();
    assert_eq!(
        reloaded
            .snapshot
            .feedback_items
            .iter()
            .find(|item| item.id == independent_feedback_id)
            .unwrap()
            .status,
        FeedbackStatus::Active
    );

    conn.execute("DELETE FROM documents WHERE id = ?", [document_id])
        .unwrap();
    let snapshot_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM analysis_snapshots", [], |row| {
            row.get(0)
        })
        .unwrap();
    let feedback_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM feedback_items", [], |row| row.get(0))
        .unwrap();
    let assessment_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM assessment_runs", [], |row| row.get(0))
        .unwrap();
    assert_eq!(
        (snapshot_count, feedback_count, assessment_count),
        (0, 0, 0)
    );
}

#[test]
fn rolls_back_a_snapshot_when_its_document_is_missing() {
    let draft = "Teams share notes because private notes slow decisions.";
    let mut conn = Connection::open_in_memory().unwrap();
    conn.pragma_update(None, "foreign_keys", "ON").unwrap();
    db::init_schema(&conn).unwrap();
    let pending = pending("missing-document", draft);

    assert!(persist_snapshot_with_connection(&mut conn, &pending).is_err());

    let snapshot_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM analysis_snapshots", [], |row| {
            row.get(0)
        })
        .unwrap();
    let feedback_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM feedback_items", [], |row| row.get(0))
        .unwrap();
    assert_eq!((snapshot_count, feedback_count), (0, 0));
}

#[test]
fn includes_persisted_missing_premises_in_conversation_checkpoint() {
    let document_id = "document-1";
    let draft = "Teams share notes because private notes slow decisions.";
    let mut conn = test_connection(document_id);
    let pending = pending(document_id, draft);
    persist_snapshot_with_connection(&mut conn, &pending).unwrap();
    let stored = load_selected_with_connection(&conn, document_id)
        .unwrap()
        .unwrap();

    let item = stored
        .snapshot
        .feedback_items
        .iter()
        .find(|item| item.argument_kind == Some(ArgumentFeedbackKind::MissingPremise))
        .unwrap();
    let checkpoint = conversation_checkpoint(&stored);
    assert!(checkpoint
        .findings
        .iter()
        .any(|f| f["id"] == item.id && f["argumentKind"] == "missing_premise"));
    assert!(checkpoint
        .evidence
        .to_string()
        .contains("Private notes slow decisions."));
}

#[test]
fn persists_argument_kinds_in_conversation_checkpoint() {
    let document_id = "document-1";
    let draft = "Teams share notes because private notes slow decisions.";
    let state = assessment_state(document_id, draft);
    let assessment = assessment_from_state(&state);
    let mut integrated: serde_json::Value =
        serde_json::from_str(&integrated_candidate(draft, &assessment)).unwrap();
    let missing_premise = integrated["argumentFindings"][0].clone();
    integrated["argumentFindings"] = serde_json::json!([missing_premise, {
        "kind": "contradiction",
        "opening": "The draft treats sharing as both the action and the outcome, so the reader cannot tell what changes and what improves. How are the action and outcome meant to differ?",
        "risk": "medium",
        "anchorPropositionKey": "claim-speed",
        "propositionKeys": ["claim-speed", "premise-delay"],
        "reasoningMoveKeys": [],
        "verificationMode": "reasoning_only"
    }]);
    let extraction =
        argument_extract::quality_gate_extraction(draft, &assessment, &integrated.to_string())
            .unwrap();
    let pending = build_pending_snapshot(
        document_id,
        draft,
        "assessment-1",
        InferenceProvenance {
            provider: ousia_inference::InferenceProviderId::OpenAi,
            model: "test-model".into(),
        },
        &assessment_state(document_id, draft),
        extraction,
        ExpressionAnalysis::empty(),
    )
    .unwrap();
    let mut conn = test_connection(document_id);
    persist_snapshot_with_connection(&mut conn, &pending).unwrap();
    let stored = load_selected_with_connection(&conn, document_id)
        .unwrap()
        .unwrap();

    let contradiction = stored
        .snapshot
        .feedback_items
        .iter()
        .find(|item| item.argument_kind == Some(ArgumentFeedbackKind::Contradiction))
        .unwrap();
    let checkpoint = conversation_checkpoint(&stored);
    assert!(checkpoint
        .findings
        .iter()
        .any(|f| f["id"] == contradiction.id && f["argumentKind"] == "contradiction"));
    assert!(checkpoint
        .evidence
        .to_string()
        .contains("Shared notes speed decisions."));
}

#[test]
fn keeps_linked_cause_and_argument_feedback_separate() {
    let document_id = "document-1";
    let draft = "Teams share notes because private notes slow decisions.";
    let extraction = argument_extraction(draft);
    let pending = build_pending_snapshot(
        document_id,
        draft,
        "assessment-1",
        InferenceProvenance {
            provider: ousia_inference::InferenceProviderId::OpenAi,
            model: "test-model".into(),
        },
        &assessment_state(document_id, draft),
        extraction,
        ExpressionAnalysis::empty(),
    )
    .unwrap();

    assert_eq!(pending.feedback.len(), 7);
    let cause_feedback = pending
        .feedback
        .iter()
        .find(|feedback| feedback.item.cause == Some(CauseLens::What))
        .unwrap();
    assert_eq!(cause_feedback.item.cause, Some(CauseLens::What));
    assert_eq!(cause_feedback.item.scope, FeedbackScope::Document);
    assert!(cause_feedback.item.anchor.is_none());
    assert_eq!(
        pending
            .feedback
            .iter()
            .filter(|feedback| feedback.item.layer == AnalysisLayer::Argument)
            .count(),
        1
    );
    assert_eq!(
        pending
            .feedback
            .iter()
            .filter(|feedback| feedback.item.layer == AnalysisLayer::Cause)
            .count(),
        4
    );
    let argument_feedback = pending
        .feedback
        .iter()
        .find(|feedback| feedback.item.layer == AnalysisLayer::Argument)
        .unwrap();
    assert_eq!(argument_feedback.item.cause, None);
    assert!(argument_feedback
        .dependencies
        .cause_lenses
        .contains(&CauseLens::Needs));
    assert!(pending.feedback.iter().any(|feedback| {
        feedback.item.layer == AnalysisLayer::Cause && feedback.item.cause == Some(CauseLens::Needs)
    }));

    let mut conn = test_connection(document_id);
    persist_snapshot_with_connection(&mut conn, &pending).unwrap();
    let stored = load_selected_with_connection(&conn, document_id)
        .unwrap()
        .unwrap();
    assert!(stored.snapshot.feedback_items.iter().any(|item| {
        item.layer == AnalysisLayer::Argument
            && item.argument_kind == Some(ArgumentFeedbackKind::MissingPremise)
    }));
    assert!(stored.snapshot.feedback_items.iter().any(|item| {
        item.layer == AnalysisLayer::Cause && item.cause == Some(CauseLens::Needs)
    }));
}

#[test]
fn keeps_cause_feedback_document_level_with_graph_dependencies() {
    let document_id = "document-1";
    let draft = "Teams share notes because private notes slow decisions.";
    let state = assessment_state(document_id, draft);
    let assessment = assessment_from_state(&state);
    let mut integrated: serde_json::Value =
        serde_json::from_str(&integrated_candidate(draft, &assessment)).unwrap();
    integrated["views"][2]["propositionKeys"] = serde_json::json!([]);
    let extraction =
        argument_extract::quality_gate_extraction(draft, &assessment, &integrated.to_string())
            .unwrap();
    let pending = build_pending_snapshot(
        document_id,
        draft,
        "assessment-1",
        InferenceProvenance {
            provider: ousia_inference::InferenceProviderId::OpenAi,
            model: "test-model".into(),
        },
        &assessment_state(document_id, draft),
        extraction,
        ExpressionAnalysis::empty(),
    )
    .unwrap();

    let feedback = pending
        .feedback
        .iter()
        .find(|feedback| feedback.item.cause == Some(CauseLens::Needs))
        .unwrap();
    assert_eq!(feedback.item.scope, FeedbackScope::Document);
    assert!(feedback.item.anchor.is_none());
    assert!(feedback.dependencies.anchor_node_id.is_none());
    assert!(feedback
        .dependencies
        .proposition_ids
        .contains(&"missing-1".to_string()));
}

#[test]
fn rejects_outdated_analysis_payloads() {
    let mut payload = serde_json::to_value(
        &pending(
            "document-1",
            "Teams share notes because private notes slow decisions.",
        )
        .payload,
    )
    .unwrap();
    payload["version"] = serde_json::json!(4);
    assert!(parse_stored_payload(&payload.to_string()).is_err());
}
