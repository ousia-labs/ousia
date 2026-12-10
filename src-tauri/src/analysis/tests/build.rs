use super::*;

#[test]
fn paragraph_coverage_reports_omissions_without_entering_feedback_or_conversations() {
    let document_id = "coverage-test";
    let draft = "Teams share notes because private notes slow decisions.\n\nAnother reason remains unrepresented.";
    let paragraphs = crate::analysis::source_paragraphs::source_paragraphs(draft);
    let coverage = vec![
        argument_extract::ParagraphCoverage {
            paragraph_id: paragraphs[0].id.clone(),
            source_span: ousia_argument_graph::SourceSpan::new(
                paragraphs[0].start,
                paragraphs[0].end,
            ),
            role: argument_extract::CoverageRole::Represented,
            proposition_ids: vec![NodeId::new("proposition-1")],
            scheme_ids: vec![NodeId::new("scheme-1")],
            note: String::new(),
        },
        argument_extract::ParagraphCoverage {
            paragraph_id: paragraphs[1].id.clone(),
            source_span: ousia_argument_graph::SourceSpan::new(
                paragraphs[1].start,
                paragraphs[1].end,
            ),
            role: argument_extract::CoverageRole::UnrepresentedReasoning,
            proposition_ids: Vec::new(),
            scheme_ids: Vec::new(),
            note: "Coverage-only omission note.".to_string(),
        },
    ];
    let mut markdown = String::new();
    append_paragraph_coverage_report(&mut markdown, draft, &coverage);
    assert!(markdown.contains("paragraph-1"));
    assert!(markdown.contains("proposition-1, scheme-1"));
    assert!(markdown.contains("Another reason remains unrepresented."));
    assert!(markdown.contains("**Unrepresented reasoning**"));
    assert!(markdown.contains("Coverage-only omission note."));
    assert!(markdown.contains("not proof"));
    let serialized = serde_json::to_value(&coverage).unwrap();
    assert_eq!(serialized[1]["role"], "unrepresented_reasoning");
    assert_eq!(serialized[1]["sourceSpan"]["start"], paragraphs[1].start);

    let mut extraction = argument_extraction(draft);
    extraction.paragraph_coverage = coverage;
    extraction.raw_argument_response = serde_json::json!({
        "paragraphCoverage": serialized,
    })
    .to_string();
    let pending = build_pending_snapshot(
        document_id,
        draft,
        "assessment-coverage",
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
    let public = serde_json::to_string(&stored.snapshot).unwrap();
    assert!(!public.contains("paragraphCoverage"));
    assert!(!public.contains("Coverage-only omission note."));
    assert!(
        !serde_json::to_string(&comparison_snapshot_from_stored(&stored).unwrap())
            .unwrap()
            .contains("Coverage-only")
    );
    let grounding = serde_json::to_string(&conversation_checkpoint(&stored)).unwrap();
    assert!(!grounding.contains("paragraphCoverage"));
    assert!(!grounding.contains("Coverage-only omission note."));
}

#[test]
fn presentation_round_trips_and_older_payloads_remain_readable() {
    let mut pending = pending(
        "overview-test",
        "Teams share notes because private notes slow decisions.",
    );
    let mut legacy = serde_json::to_value(&pending.payload).unwrap();
    legacy.as_object_mut().unwrap().remove("overview");
    legacy.as_object_mut().unwrap().remove("guidedOpening");
    let parsed_legacy = parse_stored_payload(&legacy.to_string()).unwrap();
    assert!(parsed_legacy.overview.is_none());
    assert!(parsed_legacy.guided_opening.is_none());
    pending.payload.overview = Some("The purpose is clear; capacity remains untested.".to_string());
    pending.payload.guided_opening =
        Some("Which constraint should the draft resolve first?".to_string());
    let mut conn = test_connection("overview-test");
    persist_snapshot_with_connection(&mut conn, &pending).unwrap();
    let stored = load_selected_with_connection(&conn, "overview-test")
        .unwrap()
        .unwrap();
    assert_eq!(stored.snapshot.overview, pending.payload.overview);

    let state_json: String = conn
        .query_row(
            "SELECT state_json FROM guided_sessions WHERE document_id = ?",
            ["overview-test"],
            |row| row.get(0),
        )
        .unwrap();
    let guided: crate::guided_revision::GuidedConversation =
        serde_json::from_str(&state_json).unwrap();
    assert_eq!(guided.snapshot_id, pending.id);
    assert_eq!(guided.messages.len(), 1);
    let opening = &guided.messages[0];
    assert_eq!(opening.id, format!("opening:{}", pending.id));
    assert_eq!(opening.role, "assistant");
    assert_eq!(
        opening.text,
        pending.payload.guided_opening.as_deref().unwrap()
    );
    assert_eq!(opening.origin, "analysis_update");
    assert_eq!(opening.provenance.as_ref(), Some(&pending.provenance));
    assert_eq!(opening.language, Some(pending.language));
}

#[test]
fn prepared_opening_failure_rolls_back_the_snapshot_and_epoch() {
    let mut pending = pending(
        "presentation-rollback",
        "Teams share notes because private notes slow decisions.",
    );
    pending.payload.overview = Some("The purpose is clear.".to_string());
    pending.payload.guided_opening = Some("   ".to_string());
    let mut conn = test_connection("presentation-rollback");

    assert!(persist_snapshot_with_connection(&mut conn, &pending).is_err());
    let snapshots: i64 = conn
        .query_row("SELECT COUNT(*) FROM analysis_snapshots", [], |row| {
            row.get(0)
        })
        .unwrap();
    let guided_epochs: i64 = conn
        .query_row("SELECT COUNT(*) FROM guided_sessions", [], |row| row.get(0))
        .unwrap();
    let assessment_runs: i64 = conn
        .query_row("SELECT COUNT(*) FROM assessment_runs", [], |row| row.get(0))
        .unwrap();
    let selected: (Option<String>, Option<String>) = conn
        .query_row(
            "SELECT current_analysis_snapshot_id, current_assessment_run_id FROM documents WHERE id = ?",
            ["presentation-rollback"],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(
        (snapshots, guided_epochs, assessment_runs, selected),
        (0, 0, 0, (None, None))
    );
}

#[test]
fn related_cause_risk_does_not_promote_argument_above_higher_risk_feedback() {
    let draft = "Teams share notes because private notes slow decisions.";
    let mut extraction = argument_extraction(draft);
    for finding in &mut extraction.analysis.argument_findings {
        finding.risk = RiskLevel::Low;
    }
    let pending = build_pending_snapshot(
        "ranking-test",
        draft,
        "assessment-1",
        InferenceProvenance {
            provider: ousia_inference::InferenceProviderId::OpenAi,
            model: "test-model".into(),
        },
        &assessment_state("ranking-test", draft),
        extraction,
        ExpressionAnalysis::empty(),
    )
    .unwrap();
    let argument = pending
        .feedback
        .iter()
        .find(|entry| entry.item.layer == AnalysisLayer::Argument)
        .unwrap();
    let needs = pending
        .feedback
        .iter()
        .find(|entry| entry.item.cause == Some(CauseLens::Needs))
        .unwrap();
    assert_eq!(argument.item.risk, Some(RiskLevel::Low));
    assert!(argument.item.rank > needs.item.rank);
}

#[test]
fn builds_ranked_feedback_with_exact_utf8_context() {
    let draft = "éé Teams share notes because private notes slow decisions. 文文";
    let extraction = argument_extraction(draft);
    let pending = build_pending_snapshot(
        "document-1",
        draft,
        "assessment-1",
        InferenceProvenance {
            provider: ousia_inference::InferenceProviderId::OpenAi,
            model: "test-model".into(),
        },
        &assessment_state("document-1", draft),
        extraction,
        ExpressionAnalysis::empty(),
    )
    .unwrap();

    assert_eq!(pending.feedback.len(), 7);
    let document_feedback = pending
        .feedback
        .iter()
        .filter(|feedback| feedback.item.layer == AnalysisLayer::Document)
        .collect::<Vec<_>>();
    assert_eq!(document_feedback.len(), 2);
    assert!(document_feedback.iter().any(|feedback| {
        feedback.item.document_kind == Some(DocumentFeedbackKind::Coherence)
            && feedback.item.finding == "The conclusion needs support."
    }));
    assert!(document_feedback.iter().any(|feedback| {
        feedback.item.document_kind == Some(DocumentFeedbackKind::Cohesion)
            && feedback.item.finding == "The sections concern one practice."
    }));
    assert!(document_feedback.iter().all(|feedback| {
        feedback.item.scope == FeedbackScope::Document && feedback.item.anchor.is_none()
    }));
    assert!(document_feedback.iter().all(|feedback| {
        feedback.item.dependencies.proposition_ids.is_empty()
            && feedback.item.dependencies.scheme_ids.is_empty()
            && !feedback.item.dependencies.cause_lenses.is_empty()
    }));
    let feedback = pending
        .feedback
        .iter()
        .find(|feedback| feedback.item.layer == AnalysisLayer::Argument)
        .unwrap();
    let anchor = feedback.item.anchor.as_ref().unwrap();
    assert_eq!(&draft[anchor.start..anchor.end], anchor.quote);
    assert!(draft.is_char_boundary(anchor.start));
    assert!(draft.is_char_boundary(anchor.end));
    assert!(anchor.prefix.chars().count() <= CONTEXT_CHAR_LIMIT);
    assert!(anchor.suffix.chars().count() <= CONTEXT_CHAR_LIMIT);
    assert_eq!(feedback.item.rank, 1);
    assert_eq!(feedback.item.layer, AnalysisLayer::Argument);
    assert_eq!(
        feedback.item.argument_kind,
        Some(ArgumentFeedbackKind::MissingPremise)
    );
    assert_eq!(feedback.item.cause, None);
    assert!(feedback
        .item
        .dependencies
        .cause_lenses
        .contains(&CauseLens::Needs));
    let cause_feedback = pending
        .feedback
        .iter()
        .filter(|candidate| candidate.item.layer == AnalysisLayer::Cause)
        .collect::<Vec<_>>();
    assert_eq!(cause_feedback.len(), CauseLens::all().len());
    assert!(CauseLens::all().into_iter().all(|cause| {
        cause_feedback
            .iter()
            .any(|candidate| candidate.item.cause == Some(cause))
    }));
    let needs_feedback = cause_feedback
        .iter()
        .find(|candidate| candidate.item.cause == Some(CauseLens::Needs))
        .unwrap();
    assert_eq!(
        needs_feedback.item.finding,
        "The proposal gives this commitment a defined role."
    );
    assert!(needs_feedback.item.explanation.is_empty());
    assert!(needs_feedback.item.question.is_none());
    let comparison = comparison_snapshot_from_pending(&pending).unwrap();
    assert_eq!(comparison.perspectives.len(), 6);
    assert!(comparison.perspectives[0].summary.is_none());
    assert_eq!(
        comparison.perspectives[4].articulation,
        Some(crate::analysis::types::CauseArticulation::Implicit)
    );
    assert!(comparison.perspectives[4].source_excerpt.is_none());
    let public = AnalysisSnapshot {
        id: pending.id.clone(),
        document_id: pending.document_id.clone(),
        draft_hash: pending.draft_hash.clone(),
        source_text: pending.source_text.clone(),
        source_title: pending.payload.source_title.clone(),
        assessment_run_id: pending.assessment_run_id.clone(),
        analysis_version: CURRENT_ANALYSIS_VERSION,
        provenance: pending.provenance.clone(),
        language: pending.language,
        document_analysis: pending.document_analysis.clone(),
        argument_analysis: Some(pending.payload.argument_analysis.clone()),
        overview: pending.payload.overview.clone(),
        overview_references: Vec::new(),
        overview_revealed: false,
        feedback_items: pending
            .feedback
            .iter()
            .map(|entry| entry.item.clone())
            .collect(),
        created_at: pending.created_at.clone(),
        is_current: true,
    };
    let serialized = serde_json::to_value(public).unwrap();
    assert_eq!(serialized["analysisVersion"], CURRENT_ANALYSIS_VERSION);
    assert_eq!(serialized["language"], "en");
    assert_eq!(serialized["sourceText"], draft);
    assert_eq!(serialized["sourceTitle"], pending.payload.source_title);
    assert!(serialized
        .pointer("/argumentAnalysis/graph/nodes")
        .is_some());
    assert!(serialized
        .pointer("/argumentAnalysis/causeViews/2/anchorPropositionId")
        .is_none());
    assert!(serialized
        .pointer("/argumentAnalysis/causeViews/2/diagnosis")
        .is_none());
    assert!(serialized
        .pointer("/feedbackItems/0/dependencies")
        .is_some());
    assert_eq!(
        serialized.pointer("/feedbackItems/0/dependencies/anchorNodeId"),
        Some(&serde_json::json!("proposition-1"))
    );
    assert!(serialized
        .pointer("/feedbackItems/0/argumentWeight")
        .is_none());
}

#[test]
fn persists_expression_feedback_as_one_snapshot_owned_paragraph_finding() {
    let document_id = "document-1";
    let second_paragraph = "The implementation, configuration, operation, and review process are all described before the central requirement appears.";
    let draft =
        format!("Teams share notes because private notes slow decisions.\n\n{second_paragraph}");
    let extraction = argument_extraction(&draft);
    let expression_analysis = ExpressionAnalysis {
        findings: vec![ExpressionFinding {
            paragraph_index: 1,
            kind: ExpressionFeedbackKind::OverloadedSentence,
            opening: "The paragraph carries four stages before reaching its central requirement. Separating the sequence from the requirement would make their relationship easier to follow.".to_string(),
        }],
        raw_response: r#"{"findings":[]}"#.to_string(),
    };
    let pending = build_pending_snapshot(
        document_id,
        &draft,
        "assessment-1",
        InferenceProvenance {
            provider: ousia_inference::InferenceProviderId::OpenAi,
            model: "test-model".into(),
        },
        &assessment_state(document_id, &draft),
        extraction,
        expression_analysis,
    )
    .unwrap();
    let expression = pending
        .feedback
        .iter()
        .find(|feedback| feedback.item.layer == AnalysisLayer::Expression)
        .unwrap();
    assert_eq!(
        expression.item.expression_kind,
        Some(ExpressionFeedbackKind::OverloadedSentence)
    );
    assert_eq!(expression.item.rank as usize, pending.feedback.len());
    assert_eq!(
        expression.item.anchor.as_ref().unwrap().quote,
        second_paragraph
    );
    assert!(expression.item.dependencies.proposition_ids.is_empty());
    assert!(expression.item.dependencies.scheme_ids.is_empty());
    assert!(expression.item.dependencies.cause_lenses.is_empty());

    let mut conn = test_connection(document_id);
    persist_snapshot_with_connection(&mut conn, &pending).unwrap();
    let stored = load_selected_with_connection(&conn, document_id)
        .unwrap()
        .unwrap();
    assert_eq!(stored.payload.expression_findings.len(), 1);
    let expression = stored
        .snapshot
        .feedback_items
        .iter()
        .find(|feedback| feedback.layer == AnalysisLayer::Expression)
        .unwrap();
    let context = AnalysisConversationContext::Feedback {
        feedback_id: expression.id.clone(),
    };
    assert_eq!(
        resolve_conversation_context(&stored, context.clone()).unwrap(),
        context
    );
    let checkpoint = conversation_checkpoint(&stored);
    let finding = checkpoint
        .findings
        .iter()
        .find(|f| f["id"] == expression.id)
        .unwrap();
    assert_eq!(finding["focusKey"], expression.id);
    assert_eq!(finding["anchor"]["quote"], second_paragraph);
    assert_eq!(checkpoint.source_text, stored.snapshot.source_text);
    let document = ousia_app_core::document::GuidedDocument::new(
        "Renamed".into(),
        checkpoint.source_text.clone(),
    );
    let cycle = ousia_app_core::conversation::Cycle::new(document_id, &checkpoint.snapshot_id);
    let turn = ousia_app_core::conversation::context::prepare(
        ousia_app_core::conversation::context::TurnContext {
            cycle: &cycle,
            document: &document,
            checkpoint: &checkpoint,
            focus: ousia_app_core::conversation::Focus {
                id: expression.id.clone(),
                kind: "feedback".into(),
                key: expression.id.clone(),
            },
            proposal_outcomes: serde_json::json!([]),
            language: crate::inference::AppLanguage::En,
        },
        "request",
        "Explain this remark.",
    )
    .unwrap();
    let input: serde_json::Value = serde_json::from_str(&turn.request.user_message).unwrap();
    assert_eq!(
        input["applicationContext"]["currentDocument"]["textSource"],
        "analysisCheckpoint"
    );
    assert_eq!(
        input["applicationContext"]["currentDocument"]["textVersion"],
        crate::storage::paths::draft_hash(&checkpoint.source_text)
    );
    assert!(input["applicationContext"]["currentDocument"]
        .get("paragraphs")
        .is_none());
    assert!(turn.request.instructions.contains(second_paragraph));
}

#[test]
fn cancellation_preserves_the_selected_snapshot_and_conversations() {
    let document_id = "document-1";
    let draft = "Teams share notes because private notes slow decisions.";
    let mut conn = test_connection(document_id);
    let selected = pending(document_id, draft);
    persist_snapshot_with_connection(&mut conn, &selected).unwrap();
    let conversation_json = |conn: &Connection| -> Vec<String> {
        conn.prepare("SELECT state_json FROM analysis_conversations ORDER BY id")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    };
    let before = conversation_json(&conn);
    let cancelled = crate::inference::Cancellation::default();
    cancelled.cancel();
    let replacement = pending(document_id, draft);
    assert!(cancelled
        .publish(|| persist_snapshot_with_connection(&mut conn, &replacement))
        .is_err());
    assert_eq!(
        load_selected_with_connection(&conn, document_id)
            .unwrap()
            .unwrap()
            .snapshot
            .id,
        selected.id
    );
    assert_eq!(conversation_json(&conn), before);
    let next = crate::inference::Cancellation::default();
    next.publish(|| persist_snapshot_with_connection(&mut conn, &replacement))
        .unwrap();
    assert_eq!(
        load_selected_with_connection(&conn, document_id)
            .unwrap()
            .unwrap()
            .snapshot
            .id,
        replacement.id
    );
    assert!(!next.cancel());
}

#[test]
fn invalid_argument_opening_preserves_the_selected_snapshot_and_conversations() {
    let document_id = "document-1";
    let draft = "Teams share notes because private notes slow decisions.";
    let mut conn = test_connection(document_id);
    let selected = pending(document_id, draft);
    persist_snapshot_with_connection(&mut conn, &selected).unwrap();
    let messages_before: Vec<String> = conn
        .prepare("SELECT state_json FROM analysis_conversations ORDER BY id")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();

    let state = assessment_state(document_id, draft);
    let assessment = assessment_from_state(&state);
    let mut invalid: serde_json::Value =
        serde_json::from_str(&integrated_candidate(draft, &assessment)).unwrap();
    invalid["argumentFindings"][0]["opening"] = serde_json::json!("");
    let result =
        argument_extract::quality_gate_extraction(draft, &assessment, &invalid.to_string())
            .and_then(|extraction| {
                build_pending_snapshot(
                    document_id,
                    draft,
                    "assessment-2",
                    InferenceProvenance {
                        provider: ousia_inference::InferenceProviderId::OpenAi,
                        model: "test-model".into(),
                    },
                    &assessment_state(document_id, draft),
                    extraction,
                    ExpressionAnalysis::empty(),
                )
            })
            .and_then(|pending| persist_snapshot_with_connection(&mut conn, &pending));

    assert!(result.is_err());
    assert_eq!(
        load_selected_with_connection(&conn, document_id)
            .unwrap()
            .unwrap()
            .snapshot
            .id,
        selected.id
    );
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM analysis_snapshots", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(count, 1);
    let messages_after: Vec<String> = conn
        .prepare("SELECT state_json FROM analysis_conversations ORDER BY id")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(messages_after, messages_before);
}

#[test]
fn empty_concerns_preserve_all_six_perspective_items() {
    let document_id = "document-1";
    let draft = "Teams share notes because private notes slow decisions.";
    let mut assessment = assessment_state(document_id, draft);
    for cause in assessment.lenses.values_mut() {
        cause.adequacy = CauseAdequacy::Sufficient;
        cause.risk = RiskLevel::Low;
        cause.watchouts.clear();
        cause.tensions.clear();
    }
    assessment.global_fit.tensions.clear();
    let extraction = argument_extraction(draft);
    let pending = build_pending_snapshot(
        document_id,
        draft,
        "assessment-1",
        InferenceProvenance {
            provider: ousia_inference::InferenceProviderId::OpenAi,
            model: "test-model".into(),
        },
        &assessment,
        extraction,
        ExpressionAnalysis::empty(),
    )
    .unwrap();
    let perspectives = pending
        .feedback
        .iter()
        .filter_map(|entry| entry.item.perspective())
        .collect::<Vec<_>>();
    assert_eq!(perspectives.len(), 6);
    for perspective in AnalysisPerspective::all() {
        assert!(perspectives.contains(&perspective));
    }
}

#[test]
fn invalid_expression_projection_leaves_the_selected_snapshot_unchanged() {
    let document_id = "document-1";
    let draft = "Teams share notes because private notes slow decisions.";
    let mut conn = test_connection(document_id);
    let selected = pending(document_id, draft);
    let selected_id = selected.id.clone();
    persist_snapshot_with_connection(&mut conn, &selected).unwrap();

    let extraction = argument_extraction(draft);
    let invalid_expression = ExpressionAnalysis {
        findings: vec![ExpressionFinding {
            paragraph_index: 4,
            kind: ExpressionFeedbackKind::WeakOrdering,
            opening: "The sequence obscures the relationship.".to_string(),
        }],
        raw_response: r#"{"findings":[]}"#.to_string(),
    };
    let result = build_pending_snapshot(
        document_id,
        draft,
        "assessment-1",
        InferenceProvenance {
            provider: ousia_inference::InferenceProviderId::OpenAi,
            model: "test-model".into(),
        },
        &assessment_state(document_id, draft),
        extraction,
        invalid_expression,
    );

    assert!(result.is_err());
    assert_eq!(
        load_selected_with_connection(&conn, document_id)
            .unwrap()
            .unwrap()
            .snapshot
            .id,
        selected_id
    );
}
