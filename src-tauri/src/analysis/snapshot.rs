use super::*;

pub(super) fn build_pending_snapshot(
    document_id: &str,
    source_text: &str,
    assessment_run_id: &str,
    provenance: InferenceProvenance,
    assessment_state: &AssessmentState,
    extraction: ArgumentExtraction,
    expression_analysis: ExpressionAnalysis,
) -> Result<PendingAnalysisSnapshot> {
    let language = assessment_state
        .assessment_language
        .ok_or_else(|| anyhow!("Current assessment has no application language."))?;
    let snapshot_id = format!("AN{}", Uuid::new_v4().simple());
    let created_at = paths::now_iso();
    let document_analysis = DocumentAnalysis {
        summary: assessment_state.global_fit.summary.clone(),
        coherence: assessment_state.global_fit.coherence.clone(),
        cohesion: assessment_state.global_fit.cohesion.clone(),
        tensions: assessment_state.global_fit.tensions.clone(),
        recommended_cause: assessment_state.global_fit.recommended_lens.clone(),
    };
    let mut ranked = Vec::new();

    for (document_order, view) in extraction.analysis.document_views.iter().enumerate() {
        let document_kind = document_feedback_kind(view.kind);
        let dependencies = document_feedback_dependencies(view);
        let finding = match view.kind {
            DocumentViewKind::Coherence => &assessment_state.global_fit.coherence,
            DocumentViewKind::Cohesion => &assessment_state.global_fit.cohesion,
        };
        ranked.push(RankedFeedback {
            score: 0,
            inference_order: extraction.analysis.inferences.len()
                + extraction.analysis.cause_views.len()
                + document_order,
            stored: StoredFeedbackItem {
                item: FeedbackItem {
                    id: format!("{}:document:{}", snapshot_id, document_kind),
                    snapshot_id: snapshot_id.clone(),
                    scope: FeedbackScope::Document,
                    layer: AnalysisLayer::Document,
                    document_kind: Some(document_kind),
                    argument_kind: None,
                    expression_kind: None,
                    cause: None,
                    finding: finding.clone(),
                    explanation: String::new(),
                    question: None,
                    risk: None,
                    verification_mode: None,
                    rank: 0,
                    status: FeedbackStatus::Active,
                    anchor: None,
                    dependencies: dependencies.clone(),
                    created_at: created_at.clone(),
                    updated_at: created_at.clone(),
                },
                dependencies,
                argument_weight: 0,
            },
        });
    }

    for (finding_order, finding) in extraction.analysis.argument_findings.iter().enumerate() {
        let anchor_atom = extraction
            .analysis
            .graph
            .atom(&finding.anchor_proposition_id)
            .ok_or_else(|| anyhow!("Argument finding anchor is not present in the graph."))?;
        let span = anchor_atom
            .source_spans
            .first()
            .ok_or_else(|| anyhow!("Argument finding anchor has no source span."))?;
        let anchor = feedback_anchor(source_text, span.start, span.end)?;
        let related_causes = related_cause_views(&extraction.analysis, finding);
        let argument_weight = risk_weight(finding.risk) + finding.proposition_ids.len() as i64 * 2;
        let dependencies = reasoning_feedback_dependencies(finding, &related_causes);
        let centrality = graph_centrality(
            &extraction.analysis,
            &dependencies.proposition_ids,
            &dependencies.scheme_ids,
        );
        let score = feedback_score(finding.risk, centrality);
        let id = format!(
            "{}:argument:{}:{}",
            snapshot_id,
            finding.kind.as_str(),
            finding_order + 1
        );
        ranked.push(RankedFeedback {
            score,
            inference_order: finding_order,
            stored: StoredFeedbackItem {
                item: FeedbackItem {
                    id,
                    snapshot_id: snapshot_id.clone(),
                    scope: FeedbackScope::Text,
                    layer: AnalysisLayer::Argument,
                    document_kind: None,
                    argument_kind: Some(finding.kind),
                    expression_kind: None,
                    cause: None,
                    finding: finding.opening.clone(),
                    explanation: String::new(),
                    question: None,
                    risk: Some(finding.risk),
                    verification_mode: finding.verification_mode,
                    rank: 0,
                    status: FeedbackStatus::Active,
                    anchor: Some(anchor),
                    dependencies: dependencies.clone(),
                    created_at: created_at.clone(),
                    updated_at: created_at.clone(),
                },
                dependencies,
                argument_weight,
            },
        });
    }

    for (cause_order, view) in extraction.analysis.cause_views.iter().enumerate() {
        let cause_assessment = assessment_state
            .lenses
            .get(&view.cause)
            .ok_or_else(|| anyhow!("Assessment is missing the {} cause.", view.cause))?;
        validate_cause_grounding(cause_assessment, view)?;
        let dependencies = cause_feedback_dependencies(view);
        let centrality = graph_centrality(
            &extraction.analysis,
            &dependencies.proposition_ids,
            &dependencies.scheme_ids,
        );
        ranked.push(RankedFeedback {
            score: feedback_score(cause_assessment.risk, centrality),
            inference_order: extraction.analysis.inferences.len() + cause_order,
            stored: StoredFeedbackItem {
                item: FeedbackItem {
                    id: format!("{}:cause:{}", snapshot_id, view.cause),
                    snapshot_id: snapshot_id.clone(),
                    scope: FeedbackScope::Document,
                    layer: AnalysisLayer::Cause,
                    document_kind: None,
                    argument_kind: None,
                    expression_kind: None,
                    cause: Some(view.cause),
                    finding: cause_assessment.opening.clone(),
                    explanation: String::new(),
                    question: None,
                    risk: Some(cause_assessment.risk),
                    verification_mode: None,
                    rank: 0,
                    status: FeedbackStatus::Active,
                    anchor: None,
                    dependencies: dependencies.clone(),
                    created_at: created_at.clone(),
                    updated_at: created_at.clone(),
                },
                dependencies,
                argument_weight: centrality,
            },
        });
    }

    for (expression_order, finding) in expression_analysis.findings.iter().enumerate() {
        let (start, end) = expression::paragraph_span(source_text, finding.paragraph_index)?;
        let anchor = feedback_anchor(source_text, start, end)?;
        if anchor.paragraph_index != finding.paragraph_index {
            return Err(anyhow!(
                "Expression finding paragraph does not match its source anchor."
            ));
        }
        let dependencies = FeedbackDependencies::default();
        ranked.push(RankedFeedback {
            score: -1,
            inference_order: extraction.analysis.inferences.len()
                + extraction.analysis.cause_views.len()
                + extraction.analysis.document_views.len()
                + expression_order,
            stored: StoredFeedbackItem {
                item: FeedbackItem {
                    id: format!(
                        "{}:expression:paragraph-{}",
                        snapshot_id,
                        finding.paragraph_index + 1
                    ),
                    snapshot_id: snapshot_id.clone(),
                    scope: FeedbackScope::Text,
                    layer: AnalysisLayer::Expression,
                    document_kind: None,
                    argument_kind: None,
                    expression_kind: Some(finding.kind),
                    cause: None,
                    finding: finding.opening.clone(),
                    explanation: String::new(),
                    question: None,
                    risk: None,
                    verification_mode: None,
                    rank: 0,
                    status: FeedbackStatus::Active,
                    anchor: Some(anchor),
                    dependencies: dependencies.clone(),
                    created_at: created_at.clone(),
                    updated_at: created_at.clone(),
                },
                dependencies,
                argument_weight: 0,
            },
        });
    }

    ranked.sort_by(|left, right| {
        right
            .score
            .cmp(&left.score)
            .then_with(|| left.inference_order.cmp(&right.inference_order))
            .then_with(|| left.stored.item.id.cmp(&right.stored.item.id))
    });
    let feedback = ranked
        .into_iter()
        .enumerate()
        .map(|(index, mut ranked)| {
            ranked.stored.item.rank = (index + 1) as u32;
            ranked.stored
        })
        .collect();

    Ok(PendingAnalysisSnapshot {
        id: snapshot_id,
        document_id: document_id.to_string(),
        draft_hash: paths::draft_hash(source_text),
        source_text: source_text.to_string(),
        assessment_run_id: assessment_run_id.to_string(),
        assessment: Assessment {
            lenses: assessment_state.lenses.clone(),
            global_fit: assessment_state.global_fit.clone(),
        },
        assessment_raw_response: extraction.raw_argument_response.clone(),
        provenance,
        language,
        document_analysis,
        payload: CurrentAnalysisPayload {
            version: CURRENT_ANALYSIS_VERSION,
            source_title: String::new(),
            overview: None,
            guided_opening: None,
            argument_analysis: extraction.analysis,
            expression_findings: expression_analysis.findings,
            cause_assessments: assessment_state.lenses.clone(),
            raw_argument_response: extraction.raw_argument_response,
            raw_diagnostic_response: extraction.raw_diagnostic_response,
            raw_expression_response: expression_analysis.raw_response,
        },
        feedback,
        perspective_changes: PerspectiveChanges::all_changed(),
        created_at,
    })
}

pub(super) fn comparison_snapshot_from_stored(
    stored: &StoredAnalysisSnapshot,
) -> Result<AnalysisComparisonSnapshot> {
    comparison_snapshot(
        &stored.snapshot.source_text,
        &stored.payload.cause_assessments,
        &stored.snapshot.feedback_items,
    )
}

pub(super) fn comparison_snapshot_from_pending(
    pending: &PendingAnalysisSnapshot,
) -> Result<AnalysisComparisonSnapshot> {
    let feedback_items = pending
        .feedback
        .iter()
        .map(|entry| entry.item.clone())
        .collect::<Vec<_>>();
    comparison_snapshot(
        &pending.source_text,
        &pending.payload.cause_assessments,
        &feedback_items,
    )
}

fn comparison_snapshot(
    source_text: &str,
    cause_assessments: &HashMap<CauseLens, LensHealth>,
    feedback_items: &[FeedbackItem],
) -> Result<AnalysisComparisonSnapshot> {
    let perspectives = AnalysisPerspective::all()
        .into_iter()
        .map(|perspective| {
            let matching = feedback_items
                .iter()
                .filter(|item| item.perspective() == Some(perspective))
                .collect::<Vec<_>>();
            if matching.len() != 1 {
                return Err(anyhow!(
                    "Analysis comparison requires exactly one {perspective} perspective."
                ));
            }
            let item = matching[0];
            let cause_assessment = item
                .cause
                .map(|cause| {
                    cause_assessments.get(&cause).ok_or_else(|| {
                        anyhow!("Analysis comparison is missing the {cause} assessment.")
                    })
                })
                .transpose()?;
            Ok(PerspectiveComparisonState {
                perspective,
                finding: item.finding.clone(),
                summary: cause_assessment.map(|assessment| assessment.summary.clone()),
                articulation: cause_assessment.map(|assessment| assessment.articulation),
                adequacy: cause_assessment.map(|assessment| assessment.adequacy),
                risk: cause_assessment.map(|assessment| assessment.risk),
                watchouts: cause_assessment
                    .map(|assessment| assessment.watchouts.clone())
                    .unwrap_or_default(),
                tensions: cause_assessment
                    .map(|assessment| assessment.tensions.clone())
                    .unwrap_or_default(),
                source_excerpt: item.anchor.as_ref().map(|anchor| anchor.quote.clone()),
                cause_sources: item.dependencies.cause_lenses.clone(),
            })
        })
        .collect::<Result<Vec<_>>>()?;

    Ok(AnalysisComparisonSnapshot {
        source_text: source_text.to_string(),
        perspectives,
    })
}

fn document_feedback_kind(kind: DocumentViewKind) -> DocumentFeedbackKind {
    match kind {
        DocumentViewKind::Coherence => DocumentFeedbackKind::Coherence,
        DocumentViewKind::Cohesion => DocumentFeedbackKind::Cohesion,
    }
}

fn document_feedback_dependencies(view: &DocumentView) -> FeedbackDependencies {
    FeedbackDependencies {
        anchor_node_id: None,
        cause_lenses: view.cause_sources.clone(),
        proposition_ids: Vec::new(),
        scheme_ids: Vec::new(),
    }
}

fn argument_feedback_dependencies(finding: &ArgumentFinding) -> FeedbackDependencies {
    let mut proposition_ids = finding
        .proposition_ids
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    proposition_ids.sort();
    proposition_ids.dedup();
    let mut scheme_ids = finding
        .scheme_ids
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    scheme_ids.sort();
    scheme_ids.dedup();
    FeedbackDependencies {
        anchor_node_id: Some(finding.anchor_proposition_id.to_string()),
        cause_lenses: Vec::new(),
        proposition_ids,
        scheme_ids,
    }
}

fn reasoning_feedback_dependencies(
    finding: &ArgumentFinding,
    cause_views: &[&CauseView],
) -> FeedbackDependencies {
    let mut dependencies = argument_feedback_dependencies(finding);
    for view in cause_views {
        dependencies.cause_lenses.push(view.cause);
        dependencies.proposition_ids.extend(
            view.proposition_ids
                .iter()
                .chain(view.related_missing_proposition_ids.iter())
                .map(ToString::to_string),
        );
        dependencies
            .scheme_ids
            .extend(view.scheme_ids.iter().map(ToString::to_string));
    }
    dependencies.cause_lenses.sort_by_key(|cause| {
        CauseLens::all()
            .iter()
            .position(|candidate| candidate == cause)
            .unwrap_or(usize::MAX)
    });
    dependencies.cause_lenses.dedup();
    dependencies.proposition_ids.sort();
    dependencies.proposition_ids.dedup();
    dependencies.scheme_ids.sort();
    dependencies.scheme_ids.dedup();
    dependencies
}

fn cause_feedback_dependencies(view: &CauseView) -> FeedbackDependencies {
    let mut proposition_ids = view
        .proposition_ids
        .iter()
        .chain(view.related_missing_proposition_ids.iter())
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    proposition_ids.sort();
    proposition_ids.dedup();
    let mut scheme_ids = view
        .scheme_ids
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    scheme_ids.sort();
    scheme_ids.dedup();
    FeedbackDependencies {
        anchor_node_id: None,
        cause_lenses: vec![view.cause],
        proposition_ids,
        scheme_ids,
    }
}

fn validate_cause_grounding(assessment: &LensHealth, view: &CauseView) -> Result<()> {
    if assessment.articulation == crate::analysis::types::CauseArticulation::Absent
        && (!view.proposition_ids.is_empty()
            || !view.scheme_ids.is_empty()
            || !view.related_missing_proposition_ids.is_empty())
    {
        return Err(anyhow!(
            "Absent {} cause cannot have graph coverage.",
            view.cause
        ));
    }
    Ok(())
}

fn related_cause_views<'a>(
    analysis: &'a DocumentArgumentAnalysis,
    finding: &ArgumentFinding,
) -> Vec<&'a CauseView> {
    analysis
        .cause_views
        .iter()
        .filter(|view| {
            view.related_missing_proposition_ids
                .iter()
                .any(|missing_id| {
                    finding.proposition_ids.contains(missing_id)
                        || analysis.inferences.iter().any(|inference| {
                            inference
                                .missing_premises
                                .iter()
                                .any(|missing| missing.proposition_id == *missing_id)
                                && finding.scheme_ids.contains(&inference.scheme_id)
                        })
                })
        })
        .collect()
}

fn graph_centrality(
    analysis: &DocumentArgumentAnalysis,
    proposition_ids: &[String],
    scheme_ids: &[String],
) -> i64 {
    proposition_ids
        .iter()
        .chain(scheme_ids.iter())
        .filter_map(|id| {
            let id = NodeId::new(id);
            graph_node_centrality(analysis, &id)
        })
        .max()
        .unwrap_or(0)
}

fn graph_node_centrality(analysis: &DocumentArgumentAnalysis, id: &NodeId) -> Option<i64> {
    analysis.graph.node(id).map(|_| {
        let edge_degree =
            analysis.graph.incoming_edges(id).len() + analysis.graph.outgoing_edges(id).len();
        let inference_uses = analysis
            .inferences
            .iter()
            .filter(|inference| {
                inference.scheme_id == *id
                    || inference.conclusion_id == *id
                    || inference.premise_ids.contains(id)
                    || inference
                        .missing_premises
                        .iter()
                        .any(|missing| missing.proposition_id == *id)
            })
            .count();
        i64::from(analysis.graph.major_claim_id.as_ref() == Some(id)) * 40
            + edge_degree as i64 * 5
            + inference_uses as i64 * 3
    })
}

fn feedback_score(risk: RiskLevel, centrality: i64) -> i64 {
    risk_weight(risk) * 100 + centrality
}

fn risk_weight(risk: RiskLevel) -> i64 {
    match risk {
        RiskLevel::Low => 10,
        RiskLevel::Medium => 20,
        RiskLevel::High => 30,
    }
}

fn feedback_anchor(source: &str, start: usize, end: usize) -> Result<FeedbackAnchor> {
    let quote = source
        .get(start..end)
        .ok_or_else(|| anyhow!("Feedback source span {start}..{end} is invalid."))?;
    Ok(FeedbackAnchor {
        start,
        end,
        quote: quote.to_string(),
        prefix: trailing_chars(&source[..start], CONTEXT_CHAR_LIMIT).to_string(),
        suffix: leading_chars(&source[end..], CONTEXT_CHAR_LIMIT).to_string(),
        paragraph_index: paragraph_index(source, start),
    })
}

fn trailing_chars(value: &str, limit: usize) -> &str {
    let count = value.chars().count();
    if count <= limit {
        return value;
    }
    let start = value
        .char_indices()
        .nth(count - limit)
        .map(|(index, _)| index)
        .unwrap_or(0);
    &value[start..]
}

fn leading_chars(value: &str, limit: usize) -> &str {
    let end = value
        .char_indices()
        .nth(limit)
        .map(|(index, _)| index)
        .unwrap_or(value.len());
    &value[..end]
}

fn paragraph_index(source: &str, start: usize) -> usize {
    let probe_end = source[start..]
        .chars()
        .next()
        .map(|character| start + character.len_utf8())
        .unwrap_or(start);
    source[..probe_end]
        .split("\n\n")
        .filter(|block| !block.trim().is_empty())
        .count()
        .saturating_sub(1)
}
