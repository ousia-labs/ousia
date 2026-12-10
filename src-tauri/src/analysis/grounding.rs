use super::*;

pub(crate) fn conversation_checkpoint(
    stored: &StoredAnalysisSnapshot,
) -> ousia_app_core::conversation::AnalysisCheckpoint {
    let snapshot = &stored.snapshot;
    ousia_app_core::conversation::AnalysisCheckpoint {
        snapshot_id: snapshot.id.clone(), source_text: snapshot.source_text.clone(),
        document_analysis: serde_json::json!(snapshot.document_analysis), overview: snapshot.overview.clone(),
        findings: snapshot.feedback_items.iter().map(|item| serde_json::json!({
            "id":item.id,"focusKey":item.perspective().map(|p|p.to_string()).unwrap_or_else(||item.id.clone()),
            "layer":item.layer,"finding":item.finding,"explanation":item.explanation,
            "cause":item.cause,"risk":item.risk,"anchor":item.anchor,
            "argumentKind":item.argument_kind,"expressionKind":item.expression_kind,"dependencies":item.dependencies
        })).collect(),
        evidence: serde_json::json!({"causeAssessments":stored.payload.cause_assessments,
            "argumentAnalysis":stored.payload.argument_analysis}),
    }
}

pub(crate) fn load_selected_snapshot_for_conversation(
    app: &AppHandle,
    document_id: &str,
    snapshot_id: &str,
) -> Result<StoredAnalysisSnapshot> {
    let conn = db::open_db(app)?;
    let stored = load_selected_with_connection(&conn, document_id)?
        .ok_or_else(|| anyhow!("This document has no analysis to discuss."))?;
    if stored.snapshot.id != snapshot_id {
        return Err(anyhow!(
            "The selected analysis changed. Open the current analysis and try again."
        ));
    }
    Ok(stored)
}

pub(crate) fn resolve_conversation_context(
    stored: &StoredAnalysisSnapshot,
    context: AnalysisConversationContext,
) -> Result<AnalysisConversationContext> {
    match context {
        AnalysisConversationContext::Perspective { perspective } => {
            feedback_for_perspective(stored, perspective)?;
            Ok(AnalysisConversationContext::Perspective { perspective })
        }
        AnalysisConversationContext::Feedback { feedback_id } => {
            let feedback = stored
                .feedback
                .iter()
                .find(|entry| entry.item.id == feedback_id)
                .ok_or_else(|| anyhow!("This feedback item does not belong to the analysis."))?;
            Ok(match feedback.item.perspective() {
                Some(perspective) => AnalysisConversationContext::Perspective { perspective },
                None => AnalysisConversationContext::Feedback { feedback_id },
            })
        }
    }
}

pub(super) fn feedback_for_perspective(
    stored: &StoredAnalysisSnapshot,
    perspective: AnalysisPerspective,
) -> Result<&StoredFeedbackItem> {
    stored
        .feedback
        .iter()
        .find(|entry| entry.item.perspective() == Some(perspective))
        .ok_or_else(|| anyhow!("This analysis has no {perspective} perspective."))
}
