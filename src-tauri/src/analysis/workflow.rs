use super::*;

fn current_document(
    app: &AppHandle,
    document_id: &str,
) -> Result<crate::guided_revision::GuidedDocument> {
    document::with_lock(document_id, || {
        crate::guided_revision::recover(app, document_id)?;
        crate::guided_revision::read_document(app, document_id)
    })
}

fn public_live_snapshot(
    app: &AppHandle,
    stored: &StoredAnalysisSnapshot,
) -> Result<AnalysisSnapshot> {
    let current = current_document(app, &stored.snapshot.document_id)?;
    Ok(public_snapshot(
        stored,
        &paths::draft_hash(&current.content),
        &current.title,
    ))
}

pub fn load_selected_snapshot(
    app: &AppHandle,
    document_id: &str,
) -> Result<Option<AnalysisSnapshot>> {
    let current_draft = document::load_draft(app, document_id)?;
    let current_hash = paths::draft_hash(&current_draft);
    let current_title = document::load_document_title(app, document_id)?;
    let conn = db::open_db(app)?;
    Ok(load_selected_with_connection(&conn, document_id)?
        .map(|stored| public_snapshot(&stored, &current_hash, &current_title)))
}

pub async fn refresh_analysis_with_progress(
    app: &AppHandle,
    inference: &InferenceService,
    document_id: &str,
    run_id: &str,
    cancellation: &crate::inference::Cancellation,
) -> Result<AnalysisSnapshot> {
    let has_previous_analysis = load_selected_snapshot(app, document_id)?.is_some();
    let progress = AnalysisProgressReporter::new(
        app,
        run_id,
        document_id,
        refresh_stage_plan(has_previous_analysis),
    );
    let title = document::list_documents(app)?
        .into_iter()
        .find(|document| document.id == document_id)
        .map(|document| document.title)
        .filter(|title| !title.trim().is_empty());
    let document_detail = Some(match title {
        Some(title) => format!("Examining \"{}\"", title.trim()),
        None => "Examining this document".to_string(),
    });

    progress.start(
        AnalysisProgressStage::AssessingPerspectives,
        "Assessing the perspectives",
        document_detail,
    );

    let executor = match cancellation.run(inference.executor()).await {
        Ok(executor) => executor.with_cancellation(cancellation.clone()),
        Err(error) => {
            progress.fail(error.to_string());
            return Err(error);
        }
    };
    let result = generate_and_persist(app, &executor, document_id, &progress).await;
    let stored = match result {
        Ok(stored) => stored,
        Err(error) => {
            progress.fail(error.to_string());
            return Err(error);
        }
    };
    public_live_snapshot(app, &stored)
}

pub fn set_feedback_status(
    app: &AppHandle,
    feedback_id: &str,
    status: FeedbackStatus,
) -> Result<FeedbackItem> {
    let conn = db::open_db(app)?;
    set_feedback_status_with_connection(&conn, feedback_id, status)
}

async fn generate_and_persist(
    app: &AppHandle,
    runtime: &InferenceExecutor,
    document_id: &str,
    progress: &AnalysisProgressReporter,
) -> Result<StoredAnalysisSnapshot> {
    let initial_document = current_document(app, document_id)?;
    let initial_source = initial_document.content;
    let initial_hash = paths::draft_hash(&initial_source);
    let initial_title = initial_document.title;
    let conn = db::open_db(app)?;
    let previous = load_selected_with_connection(&conn, document_id)?;
    drop(conn);
    let recording = app
        .state::<crate::analysis::recording::AnalysisRecording>()
        .begin(
            &paths::app_dir(app)?.join("analysis-debug"),
            crate::analysis::recording::RunMetadata {
                document_id: document_id.to_string(),
                title: initial_title.clone(),
                source: initial_source.clone(),
                source_hash: initial_hash.clone(),
                provenance: runtime.provenance(),
                language: runtime.language(),
            },
        );
    let runtime = runtime
        .clone()
        .with_recording(recording.as_ref().map(|guard| guard.recording.clone()));
    let result = generate_fresh_analysis(
        app,
        &runtime,
        document_id,
        initial_source,
        initial_hash,
        initial_title,
        previous,
        progress,
    )
    .await;
    if let Some(recording) = recording {
        let outcome = if result.is_ok() {
            "completed"
        } else if runtime.is_cancelled() {
            "cancelled"
        } else {
            "failed"
        };
        recording.finish(
            outcome,
            result.as_ref().err().map(|error| format!("{error:#}")),
        );
    }
    result
}

#[allow(clippy::too_many_arguments)]
async fn generate_fresh_analysis(
    app: &AppHandle,
    runtime: &InferenceExecutor,
    document_id: &str,
    initial_source: String,
    initial_hash: String,
    initial_title: String,
    previous: Option<StoredAnalysisSnapshot>,
    progress: &AnalysisProgressReporter,
) -> Result<StoredAnalysisSnapshot> {
    let run_started = std::time::Instant::now();
    let provenance = runtime.provenance();
    runtime.record_stage("cause_assessment");
    let provisional = assessment::generate_assessment(runtime, &initial_source).await?;
    progress.complete(
        AnalysisProgressStage::AssessingPerspectives,
        "Perspectives assessed",
        Some(provisional.progress_summary.clone()),
    );
    progress.start(
        AnalysisProgressStage::MappingArgument,
        "Mapping the argument",
        Some(provisional.progress_summary.clone()),
    );
    let provisional_state = assessment_state_for_run(
        document_id,
        &initial_hash,
        None,
        provenance.clone(),
        runtime.language(),
        provisional.assessment.clone(),
    );
    runtime.record_stage("integrated_argument_analysis");
    let extraction = argument_extract::extract_draft(
        runtime,
        &initial_source,
        &provisional_state,
        Some(progress),
    )
    .await?;
    // All stages stay grounded in the captured source, not live editor saves.
    let source_text = initial_source.as_str();
    let draft_hash = initial_hash.clone();
    if extraction.draft_hash != draft_hash || provisional_state.current_draft_hash != draft_hash {
        return Err(anyhow!(
            "Analysis extraction does not match its captured source."
        ));
    }
    let assessment_run_id = format!("AR{}", Uuid::new_v4().simple());
    let final_assessment_state = assessment_state_for_run(
        document_id,
        &draft_hash,
        Some(assessment_run_id.clone()),
        provenance.clone(),
        runtime.language(),
        extraction.final_assessment.clone(),
    );
    let mut debug_report = runtime.recording().map(|recording| AnalysisDebugReport {
        run_id: recording.id(),
        outcome: "pending".to_string(),
        document_id: document_id.to_string(),
        title: initial_title.clone(),
        source: initial_source.clone(),
        source_hash: initial_hash.clone(),
        provenance: provenance.clone(),
        language: runtime.language(),
        requested_reasoning: HashMap::from([
            ("assessment".to_string(), "high".to_string()),
            ("integratedAnalysis".to_string(), "high".to_string()),
        ]),
        effective_reasoning: None,
        elapsed_ms: 0,
        assessment_repaired: provisional.repaired,
        integrated_analysis_repaired: extraction.repaired,
        initial_assessment: provisional.assessment.clone(),
        final_assessment: extraction.final_assessment.clone(),
        assessment_changes: assessment_field_changes(
            &provisional.assessment,
            &extraction.final_assessment,
        ),
        assessment_revisions: extraction.assessment_revisions.clone(),
        revision_warnings: extraction.revision_warnings.clone(),
        paragraph_coverage: extraction.paragraph_coverage.clone(),
        argument_analysis: extraction.analysis.clone(),
        raw_assessment_responses: provisional.raw_responses.clone(),
        raw_integrated_responses: extraction.raw_integrated_responses.clone(),
    });

    let mut final_progress_summary = extraction.diagnostic_progress_summary.clone();
    progress.complete(
        AnalysisProgressStage::CheckingFindings,
        "Findings checked",
        Some(final_progress_summary.clone()),
    );
    progress.start(
        AnalysisProgressStage::ReviewingExpression,
        "Reviewing the writing",
        Some(final_progress_summary.clone()),
    );
    let title = initial_title.as_str();
    runtime.record_stage("expression_review");
    let expression_analysis = expression::analyze(runtime, title, source_text).await?;
    let mut pending = build_pending_snapshot(
        document_id,
        source_text,
        &assessment_run_id,
        provenance,
        &final_assessment_state,
        extraction,
        expression_analysis,
    )?;
    pending.payload.source_title = title.to_string();
    if let Some(previous) = previous.as_ref() {
        progress.complete(
            AnalysisProgressStage::ReviewingExpression,
            "Writing reviewed",
            Some(final_progress_summary.clone()),
        );
        progress.start(
            AnalysisProgressStage::ComparingAnalyses,
            "Comparing with the previous analysis",
            Some(final_progress_summary.clone()),
        );
        let comparison =
            comparison_snapshot_from_stored(previous).and_then(|previous_comparison| {
                comparison_snapshot_from_pending(&pending)
                    .map(|current_comparison| (previous_comparison, current_comparison))
            });
        if let Ok((previous_comparison, current_comparison)) = comparison {
            runtime.record_stage("analysis_comparison");
            pending.perspective_changes =
                analysis_change::compare(runtime, &previous_comparison, &current_comparison)
                    .await
                    .unwrap_or_else(|error| {
                        if let Some(recording) = runtime.recording() {
                            recording.event(
                                "comparison_fallback",
                                serde_json::json!({
                                    "error": format!("{error:#}"),
                                }),
                            );
                        }
                        PerspectiveChanges::all_changed()
                    });
            final_progress_summary = pending.perspective_changes.progress_summary().to_string();
        }
    }

    let previous_stage = if previous.is_some() {
        AnalysisProgressStage::ComparingAnalyses
    } else {
        AnalysisProgressStage::ReviewingExpression
    };
    progress.complete(
        previous_stage,
        "Review complete",
        Some(final_progress_summary.clone()),
    );
    progress.start(
        AnalysisProgressStage::CreatingOverview,
        "Preparing the analysis overview",
        None,
    );
    let current_checkpoint = serde_json::json!({
        "title": pending.payload.source_title,
        "sourceText": pending.source_text,
        "documentAnalysis": pending.document_analysis,
        "argumentAnalysis": pending.payload.argument_analysis,
        "causeAssessments": pending.payload.cause_assessments,
        "feedback": pending.feedback.iter().map(|entry| &entry.item).collect::<Vec<_>>(),
    });
    let previous_checkpoint = previous.as_ref().map(|stored| {
        serde_json::json!({
            "title": stored.payload.source_title,
            "sourceText": stored.snapshot.source_text,
            "documentAnalysis": stored.snapshot.document_analysis,
            "argumentAnalysis": stored.payload.argument_analysis,
            "causeAssessments": stored.payload.cause_assessments,
            "feedback": stored.snapshot.feedback_items,
        })
    });
    runtime.record_stage("overview_and_guided_opening");
    let presentation = crate::analysis::overview::generate(
        runtime,
        previous_checkpoint.as_ref(),
        &current_checkpoint,
    )
    .await?;
    pending.payload.overview = Some(presentation.overview);
    pending.payload.guided_opening = Some(presentation.guided_opening);

    runtime.record_stage("publication");
    let mut conn = db::open_db(app)?;
    runtime.publish(|| persist_snapshot_with_connection(&mut conn, &pending))?;
    let stored = load_selected_with_connection(&conn, document_id)?
        .ok_or_else(|| anyhow!("Persisted analysis snapshot could not be loaded."))?;
    if let Some(report) = debug_report.as_mut() {
        report.outcome = "completed".to_string();
        report.elapsed_ms = run_started.elapsed().as_millis();
        if let Err(error) = write_analysis_debug_report(app, report) {
            if let Some(recording) = runtime.recording() {
                recording.write_error(&format!("Could not write analysis report: {error:#}"));
            }
        }
    }
    progress.complete(
        AnalysisProgressStage::CreatingOverview,
        "Analysis complete",
        Some(final_progress_summary),
    );
    Ok(stored)
}

fn assessment_state_for_run(
    document_id: &str,
    draft_hash: &str,
    run_id: Option<String>,
    provenance: InferenceProvenance,
    language: AppLanguage,
    mut assessment: Assessment,
) -> AssessmentState {
    assessment.global_fit.recommended_lens =
        store::recommended_lens_for_assessment(&assessment.lenses);
    AssessmentState {
        document_id: document_id.to_string(),
        current_draft_hash: draft_hash.to_string(),
        current_assessment_run_id: run_id,
        assessment_draft_hash: Some(draft_hash.to_string()),
        assessment_provenance: Some(provenance),
        assessment_language: Some(language),
        dirty_since_assessment: false,
        lenses: assessment.lenses,
        global_fit: assessment.global_fit,
    }
}
