use super::*;

pub(super) fn persist_snapshot_with_connection(
    conn: &mut Connection,
    pending: &PendingAnalysisSnapshot,
) -> Result<()> {
    let transaction = conn.transaction()?;
    persist_snapshot_in_transaction(&transaction, pending)?;
    transaction.commit()?;
    Ok(())
}

pub(super) fn persist_snapshot_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    pending: &PendingAnalysisSnapshot,
) -> Result<()> {
    if let Some(overview) = &pending.payload.overview {
        paragraph_links::resolve_paragraph_links(
            overview,
            &pending.source_text,
            &pending.draft_hash,
        )?;
    }
    transaction.execute(
        r#"
        INSERT INTO assessment_runs (
          id, document_id, draft_hash, draft_markdown, assessment_json,
          raw_response, inference_provider, inference_model,
          generation_language, created_at
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
        params![
            &pending.assessment_run_id,
            &pending.document_id,
            &pending.draft_hash,
            &pending.source_text,
            serde_json::to_string(&store::normalize_assessment(pending.assessment.clone()))?,
            &pending.assessment_raw_response,
            pending.provenance.provider.as_str(),
            &pending.provenance.model,
            pending.language.as_str(),
            &pending.created_at,
        ],
    )?;
    transaction.execute(
        r#"
        INSERT INTO analysis_snapshots (
          id, document_id, draft_hash, source_text, assessment_run_id,
          document_analysis_json, internal_analysis_json, inference_provider,
          inference_model, generation_language, created_at
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
        params![
            &pending.id,
            &pending.document_id,
            &pending.draft_hash,
            &pending.source_text,
            &pending.assessment_run_id,
            serde_json::to_string(&pending.document_analysis)?,
            serde_json::to_string(&pending.payload)?,
            pending.provenance.provider.as_str(),
            &pending.provenance.model,
            pending.language.as_str(),
            &pending.created_at,
        ],
    )?;

    for feedback in &pending.feedback {
        transaction.execute(
            r#"
            INSERT INTO feedback_items (
              id, snapshot_id, scope, layer, document_kind, argument_kind, expression_kind, cause, finding,
              explanation, question, risk, verification_mode, rank, status, anchor_json,
              dependency_json, argument_weight, created_at, updated_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
            params![
                &feedback.item.id,
                &feedback.item.snapshot_id,
                feedback.item.scope.to_string(),
                feedback.item.layer.to_string(),
                feedback.item.document_kind.map(|kind| kind.to_string()),
                feedback.item.argument_kind.map(|kind| kind.to_string()),
                feedback.item.expression_kind.map(|kind| kind.to_string()),
                feedback.item.cause.map(|cause| cause.to_string()),
                &feedback.item.finding,
                &feedback.item.explanation,
                &feedback.item.question,
                feedback.item.risk.map(risk_name),
                feedback.item.verification_mode.map(|mode| mode.to_string()),
                i64::from(feedback.item.rank),
                feedback.item.status.to_string(),
                feedback
                    .item
                    .anchor
                    .as_ref()
                    .map(serde_json::to_string)
                    .transpose()?,
                serde_json::to_string(&feedback.dependencies)?,
                feedback.argument_weight,
                &feedback.item.created_at,
                &feedback.item.updated_at,
            ],
        )?;
    }

    let feedback_items = pending
        .feedback
        .iter()
        .map(|feedback| feedback.item.clone())
        .collect::<Vec<_>>();
    analysis_conversation::append_perspective_epochs_with_connection(
        transaction,
        analysis_conversation::PerspectiveEpochInput {
            document_id: &pending.document_id,
            snapshot_id: &pending.id,
            draft_hash: &pending.draft_hash,
            provenance: &pending.provenance,
            language: pending.language,
            created_at: &pending.created_at,
            source_text: &pending.source_text,
            feedback_items: &feedback_items,
            perspective_changes: &pending.perspective_changes,
        },
    )?;

    let updated = transaction.execute(
        "UPDATE documents SET current_analysis_snapshot_id = ?, current_assessment_run_id = ?, updated_at = ? WHERE id = ?",
        params![
            &pending.id,
            &pending.assessment_run_id,
            paths::now_iso(),
            &pending.document_id
        ],
    )?;
    if updated != 1 {
        return Err(anyhow!(
            "Cannot select analysis snapshot for unknown document {}.",
            pending.document_id
        ));
    }
    crate::conversation::begin(transaction, &pending.document_id, &pending.id)?;
    crate::guided_revision::store_epoch(transaction, &pending.document_id, &pending.id)?;
    if let Some(opening) = pending.payload.guided_opening.as_deref() {
        crate::guided_revision::store_prepared_opening(
            transaction,
            &pending.document_id,
            &pending.id,
            opening,
            &pending.provenance,
            pending.language,
            &pending.created_at,
        )?;
    }
    Ok(())
}

pub(super) fn load_selected_with_connection(
    conn: &Connection,
    document_id: &str,
) -> Result<Option<StoredAnalysisSnapshot>> {
    let row = conn
        .query_row(
            r#"
            SELECT
              snapshot.id,
              snapshot.document_id,
              snapshot.draft_hash,
              snapshot.source_text,
              snapshot.assessment_run_id,
              snapshot.document_analysis_json,
              snapshot.internal_analysis_json,
              snapshot.inference_provider,
              snapshot.inference_model,
              snapshot.generation_language,
              snapshot.created_at,
              snapshot.overview_revealed
            FROM documents AS document
            JOIN analysis_snapshots AS snapshot
              ON snapshot.id = document.current_analysis_snapshot_id
            WHERE document.id = ?
            "#,
            [document_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, String>(8)?,
                    row.get::<_, String>(9)?,
                    row.get::<_, String>(10)?,
                    row.get::<_, bool>(11)?,
                ))
            },
        )
        .optional()?;
    let Some((
        id,
        document_id,
        draft_hash,
        source_text,
        assessment_run_id,
        document_json,
        payload_json,
        provider,
        model,
        language,
        created_at,
        overview_revealed,
    )) = row
    else {
        return Ok(None);
    };
    let stored_version = serde_json::from_str::<serde_json::Value>(&payload_json)
        .ok()
        .and_then(|value| value.get("version").and_then(serde_json::Value::as_u64));
    if stored_version != Some(u64::from(CURRENT_ANALYSIS_VERSION)) {
        eprintln!(
            "[analysis] Preserving unsupported analysis snapshot {id} (version {:?}); a new Analyze run is required.",
            stored_version
        );
        return Ok(None);
    }
    let document_analysis =
        serde_json::from_str(&document_json).context("Stored document analysis is invalid.")?;
    let payload = parse_stored_payload(&payload_json)?;
    let feedback = load_feedback_with_connection(conn, &id)?;
    validate_feedback_anchors(&source_text, &feedback)?;
    let feedback_items = feedback.iter().map(|entry| entry.item.clone()).collect();
    let analysis_version = payload.version;
    let argument_analysis = Some(payload.argument_analysis.clone());
    let overview_content = payload
        .overview
        .as_deref()
        .map(|text| paragraph_links::resolve_paragraph_links(text, &source_text, &draft_hash))
        .transpose()?;
    let (overview, overview_references) = match overview_content {
        Some(content) => (Some(content.text), content.references),
        None => (None, Vec::new()),
    };

    Ok(Some(StoredAnalysisSnapshot {
        snapshot: AnalysisSnapshot {
            id,
            document_id,
            draft_hash,
            source_text,
            source_title: payload.source_title.clone(),
            assessment_run_id,
            analysis_version,
            provenance: InferenceProvenance {
                provider: InferenceProviderId::from_str(&provider)?,
                model,
            },
            language: AppLanguage::from_str(&language)?,
            document_analysis,
            argument_analysis,
            overview,
            overview_references,
            overview_revealed,
            feedback_items,
            created_at,
            is_current: false,
        },
        payload,
        feedback,
    }))
}

pub fn mark_overview_revealed(app: &AppHandle, document_id: &str, snapshot_id: &str) -> Result<()> {
    mark_overview_revealed_with_connection(&db::open_db(app)?, document_id, snapshot_id)
}

pub(super) fn mark_overview_revealed_with_connection(
    conn: &Connection,
    document_id: &str,
    snapshot_id: &str,
) -> Result<()> {
    let updated = conn.execute(
        "UPDATE analysis_snapshots SET overview_revealed = 1 WHERE id = ? AND document_id = ?",
        params![snapshot_id, document_id],
    )?;
    if updated != 1 {
        return Err(anyhow!(
            "Analysis snapshot does not belong to this document."
        ));
    }
    Ok(())
}

pub(super) fn parse_stored_payload(value: &str) -> Result<CurrentAnalysisPayload> {
    let payload: CurrentAnalysisPayload =
        serde_json::from_str(value).context("Stored internal analysis is invalid.")?;
    if payload.version != CURRENT_ANALYSIS_VERSION {
        return Err(anyhow!(
            "Stored analysis version {} is not supported.",
            payload.version
        ));
    }
    Ok(payload)
}

pub(super) fn validate_feedback_anchors(
    source_text: &str,
    feedback: &[StoredFeedbackItem],
) -> Result<()> {
    for entry in feedback {
        let Some(anchor) = &entry.item.anchor else {
            continue;
        };
        let quote = source_text
            .get(anchor.start..anchor.end)
            .ok_or_else(|| anyhow!("Stored feedback {} has an invalid anchor.", entry.item.id))?;
        if quote != anchor.quote {
            return Err(anyhow!(
                "Stored feedback {} does not match its source quote.",
                entry.item.id
            ));
        }
    }
    Ok(())
}

#[derive(Debug)]
struct RawFeedbackRow {
    id: String,
    snapshot_id: String,
    scope: String,
    layer: String,
    document_kind: Option<String>,
    argument_kind: Option<String>,
    expression_kind: Option<String>,
    cause: Option<String>,
    finding: String,
    explanation: String,
    question: Option<String>,
    risk: Option<String>,
    verification_mode: Option<String>,
    rank: i64,
    status: String,
    anchor_json: Option<String>,
    dependency_json: String,
    argument_weight: i64,
    created_at: String,
    updated_at: String,
}

fn load_feedback_with_connection(
    conn: &Connection,
    snapshot_id: &str,
) -> Result<Vec<StoredFeedbackItem>> {
    let mut statement = conn.prepare(
        r#"
        SELECT
          id, snapshot_id, scope, layer, document_kind, argument_kind, expression_kind, cause, finding,
          explanation, question, risk, verification_mode, rank, status, anchor_json,
          dependency_json, argument_weight, created_at, updated_at
        FROM feedback_items
        WHERE snapshot_id = ?
        ORDER BY rank ASC, id ASC
        "#,
    )?;
    let rows = statement.query_map([snapshot_id], |row| {
        Ok(RawFeedbackRow {
            id: row.get(0)?,
            snapshot_id: row.get(1)?,
            scope: row.get(2)?,
            layer: row.get(3)?,
            document_kind: row.get(4)?,
            argument_kind: row.get(5)?,
            expression_kind: row.get(6)?,
            cause: row.get(7)?,
            finding: row.get(8)?,
            explanation: row.get(9)?,
            question: row.get(10)?,
            risk: row.get(11)?,
            verification_mode: row.get(12)?,
            rank: row.get(13)?,
            status: row.get(14)?,
            anchor_json: row.get(15)?,
            dependency_json: row.get(16)?,
            argument_weight: row.get(17)?,
            created_at: row.get(18)?,
            updated_at: row.get(19)?,
        })
    })?;

    rows.map(|row| stored_feedback_from_row(row?)).collect()
}

fn stored_feedback_from_row(row: RawFeedbackRow) -> Result<StoredFeedbackItem> {
    let dependencies: FeedbackDependencies = serde_json::from_str(&row.dependency_json)
        .context("Stored feedback dependencies are invalid.")?;
    let item = FeedbackItem {
        id: row.id,
        snapshot_id: row.snapshot_id,
        scope: FeedbackScope::from_str(&row.scope).map_err(anyhow::Error::msg)?,
        layer: AnalysisLayer::from_str(&row.layer).map_err(anyhow::Error::msg)?,
        document_kind: row
            .document_kind
            .map(|kind| DocumentFeedbackKind::from_str(&kind).map_err(anyhow::Error::msg))
            .transpose()?,
        argument_kind: row
            .argument_kind
            .map(|kind| ArgumentFeedbackKind::from_str(&kind).map_err(anyhow::Error::msg))
            .transpose()?,
        expression_kind: row
            .expression_kind
            .map(|kind| ExpressionFeedbackKind::from_str(&kind).map_err(anyhow::Error::msg))
            .transpose()?,
        cause: row
            .cause
            .map(|cause| CauseLens::from_str(&cause).map_err(anyhow::Error::msg))
            .transpose()?,
        finding: row.finding,
        explanation: row.explanation,
        question: row.question,
        risk: row.risk.map(|risk| risk_from_name(&risk)).transpose()?,
        verification_mode: row
            .verification_mode
            .map(|mode| AssumptionVerificationMode::from_str(&mode).map_err(anyhow::Error::msg))
            .transpose()?,
        rank: u32::try_from(row.rank).context("Stored feedback rank is invalid.")?,
        status: FeedbackStatus::from_str(&row.status).map_err(anyhow::Error::msg)?,
        anchor: row
            .anchor_json
            .map(|anchor| serde_json::from_str(&anchor).map_err(anyhow::Error::from))
            .transpose()?,
        dependencies: dependencies.clone(),
        created_at: row.created_at,
        updated_at: row.updated_at,
    };
    validate_feedback_kind(&item)?;
    Ok(StoredFeedbackItem {
        item,
        dependencies,
        argument_weight: row.argument_weight,
    })
}

pub(super) fn validate_feedback_kind(item: &FeedbackItem) -> Result<()> {
    let valid = match item.layer {
        AnalysisLayer::Document => {
            item.document_kind.is_some()
                && item.argument_kind.is_none()
                && item.expression_kind.is_none()
                && item.cause.is_none()
        }
        AnalysisLayer::Argument => {
            item.document_kind.is_none()
                && item.argument_kind.is_some()
                && item.expression_kind.is_none()
                && item.cause.is_none()
        }
        AnalysisLayer::Cause => {
            item.document_kind.is_none()
                && item.argument_kind.is_none()
                && item.expression_kind.is_none()
                && item.cause.is_some()
        }
        AnalysisLayer::Expression => {
            item.document_kind.is_none()
                && item.argument_kind.is_none()
                && item.expression_kind.is_some()
                && item.cause.is_none()
        }
    };
    if !valid {
        return Err(anyhow!(
            "Stored feedback {} has invalid layer metadata.",
            item.id
        ));
    }
    Ok(())
}

pub(super) fn set_feedback_status_with_connection(
    conn: &Connection,
    feedback_id: &str,
    status: FeedbackStatus,
) -> Result<FeedbackItem> {
    let updated_at = paths::now_iso();
    let updated = conn.execute(
        r#"
        UPDATE feedback_items
        SET status = ?, updated_at = ?
        WHERE id = ?
          AND snapshot_id IN (
            SELECT current_analysis_snapshot_id
            FROM documents
            WHERE current_analysis_snapshot_id IS NOT NULL
          )
        "#,
        params![status.to_string(), &updated_at, feedback_id],
    )?;
    if updated != 1 {
        return Err(anyhow!(
            "Feedback item is not part of a selected analysis snapshot."
        ));
    }

    let snapshot_id = conn.query_row(
        "SELECT snapshot_id FROM feedback_items WHERE id = ?",
        [feedback_id],
        |row| row.get::<_, String>(0),
    )?;
    load_feedback_with_connection(conn, &snapshot_id)?
        .into_iter()
        .find(|feedback| feedback.item.id == feedback_id)
        .map(|feedback| feedback.item)
        .ok_or_else(|| anyhow!("Updated feedback item could not be loaded."))
}

pub(super) fn public_snapshot(
    stored: &StoredAnalysisSnapshot,
    current_hash: &str,
    current_title: &str,
) -> AnalysisSnapshot {
    let mut snapshot = stored.snapshot.clone();
    snapshot.is_current = snapshot_matches(stored, current_hash, current_title);
    snapshot
}

pub(super) fn snapshot_matches(
    stored: &StoredAnalysisSnapshot,
    current_hash: &str,
    current_title: &str,
) -> bool {
    stored.snapshot.draft_hash == current_hash
        && stored.payload.source_title == current_title
        && stored.snapshot.analysis_version == CURRENT_ANALYSIS_VERSION
}

fn risk_name(risk: RiskLevel) -> &'static str {
    match risk {
        RiskLevel::Low => "low",
        RiskLevel::Medium => "medium",
        RiskLevel::High => "high",
    }
}

fn risk_from_name(value: &str) -> Result<RiskLevel> {
    match value {
        "low" => Ok(RiskLevel::Low),
        "medium" => Ok(RiskLevel::Medium),
        "high" => Ok(RiskLevel::High),
        other => Err(anyhow!("Unknown feedback risk: {other}")),
    }
}
