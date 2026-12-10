use super::*;

pub(super) fn next_edge_value(counter: &mut usize, from: NodeId, to: NodeId) -> Edge {
    let edge = Edge::new(EdgeId::new(format!("edge-{}", *counter)), from, to);
    *counter += 1;
    edge
}

pub(super) fn build_integrated_graph(
    propositions: Vec<RawAnchoredProposition>,
    moves: Vec<RawReferencedReasoningMove>,
    source: &str,
) -> (PartialArgumentAnalysis, Vec<String>) {
    let mut issues = Vec::new();
    let mut keys = HashSet::new();
    let mut unavailable_local_keys = HashSet::new();
    for (index, proposition) in propositions.iter().enumerate() {
        declare_local_key(
            proposition.key.as_deref(),
            &format!("proposition {}", index + 1),
            &mut keys,
            &mut unavailable_local_keys,
            &mut issues,
        );
    }
    for (index, reasoning) in moves.iter().enumerate() {
        let label = format!("reasoning move {} (`{}`)", index + 1, reasoning.key);
        declare_local_key(
            Some(&reasoning.key),
            &label,
            &mut keys,
            &mut unavailable_local_keys,
            &mut issues,
        );
    }

    let conclusions = moves
        .iter()
        .map(|m| m.conclusion_key.as_str())
        .collect::<HashSet<_>>();
    let premises = moves
        .iter()
        .flat_map(|m| m.stated_premise_keys.iter().map(String::as_str))
        .collect::<HashSet<_>>();
    let mut graph = ArgumentGraph::new();
    let mut proposition_refs = HashMap::new();
    for (index, proposition) in propositions.iter().enumerate() {
        let key = proposition.key.as_deref().unwrap_or_default().trim();
        if key.is_empty() || unavailable_local_keys.contains(key) {
            continue;
        }
        let label = format!("proposition `{key}`");
        let text = required_text(&proposition.text, &format!("{label} text"), &mut issues);
        let spans = resolved_proposition_spans(source, proposition, &label, &mut issues);
        let role = if premises.contains(key) && !conclusions.contains(key) {
            AtomRole::Premise
        } else {
            AtomRole::Claim
        };
        let id = NodeId::new(format!("proposition-{}", index + 1));
        let mut atom = AtomNode::new(id.clone(), role, PropositionOrigin::Stated, text);
        atom.source_spans = spans;
        graph.add_atom(atom);
        proposition_refs.insert(key.to_string(), id);
    }
    // Only the stated table can supply a move's conclusion or stated premises.
    let stated_refs = proposition_refs.clone();
    let mut scheme_refs = HashMap::new();
    let mut inferences = Vec::new();
    let mut next_edge = 1;
    for (index, reasoning) in moves.into_iter().enumerate() {
        let number = index + 1;
        let move_key = reasoning.key.trim().to_string();
        let label = format!("reasoning move `{move_key}`");
        if move_key.is_empty() || unavailable_local_keys.contains(&move_key) {
            continue;
        }
        let issue_start = issues.len();
        let expected_stated_premise_count = reasoning
            .stated_premise_keys
            .iter()
            .collect::<HashSet<_>>()
            .len();
        let conclusion = resolve_local_ref(
            &stated_refs,
            &unavailable_local_keys,
            &reasoning.conclusion_key,
            &format!("{label} stated conclusion"),
            &mut issues,
        );
        let premise_ids = resolve_local_refs(
            &stated_refs,
            &unavailable_local_keys,
            &reasoning.stated_premise_keys,
            &format!("{label} stated premises"),
            &mut issues,
        );
        if premise_ids.is_empty() && reasoning.missing_premises.is_empty() {
            issues.push(format!("{label} has no premise input."));
        }
        if conclusion
            .as_ref()
            .is_some_and(|conclusion_id| premise_ids.contains(conclusion_id))
        {
            issues.push(format!(
                "{label} uses the same proposition as premise and conclusion."
            ));
        }
        let expected_missing_count = reasoning.missing_premises.len();
        let mut prepared_missing = Vec::new();
        for (index, missing) in reasoning.missing_premises.into_iter().enumerate() {
            let missing_label = format!("{label} missing premise {}", index + 1);
            let text = required_text(&missing.text, &format!("{missing_label} text"), &mut issues);
            let why_needed = required_text(
                &missing.why_needed,
                &format!("{missing_label} whyNeeded"),
                &mut issues,
            );
            let id = NodeId::new(if index == 0 {
                format!("missing-{number}")
            } else {
                format!("missing-{number}-{}", index + 1)
            });
            prepared_missing.push((
                id,
                text,
                why_needed,
                missing.risk,
                missing.verification_mode,
            ));
        }
        if issues.len() != issue_start
            || conclusion.is_none()
            || premise_ids.len() != expected_stated_premise_count
            || prepared_missing.len() != expected_missing_count
        {
            unavailable_local_keys.insert(move_key);
            continue;
        }
        let Some(conclusion_id) = conclusion else {
            continue;
        };
        let scheme_id = NodeId::new(format!("scheme-{number}"));
        graph.add_scheme(SchemeNode::new(scheme_id.clone(), reasoning.relation));
        scheme_refs.insert(move_key, scheme_id.clone());
        for premise in &premise_ids {
            graph.add_edge(next_edge_value(
                &mut next_edge,
                premise.clone(),
                scheme_id.clone(),
            ));
        }
        let mut missing_premises = Vec::new();
        for (id, text, why_needed, risk, verification_mode) in prepared_missing {
            graph.add_atom(AtomNode::new(
                id.clone(),
                AtomRole::Assumption,
                PropositionOrigin::Missing,
                text,
            ));
            graph.add_edge(next_edge_value(
                &mut next_edge,
                id.clone(),
                scheme_id.clone(),
            ));
            missing_premises.push(MissingPremise {
                proposition_id: id,
                why_needed,
                risk,
                verification_mode,
            });
        }
        graph.add_edge(next_edge_value(
            &mut next_edge,
            scheme_id.clone(),
            conclusion_id.clone(),
        ));
        inferences.push(ArgumentInference {
            scheme_id,
            premise_ids,
            conclusion_id,
            missing_premises,
        });
    }
    graph.major_claim_id = inferences
        .first()
        .map(|inference| inference.conclusion_id.clone())
        .or_else(|| {
            propositions
                .iter()
                .find_map(|p| proposition_refs.get(p.key.as_deref()?.trim()).cloned())
        });
    if issues.is_empty() {
        if let Err(error) = graph.validate_against_source(source) {
            issues.push(format!("Argument graph is invalid: {error}"));
        }
    }
    (
        PartialArgumentAnalysis {
            graph,
            inferences,
            proposition_refs,
            scheme_refs,
            unavailable_local_keys,
        },
        issues,
    )
}

pub(super) fn declare_local_key(
    key: Option<&str>,
    label: &str,
    keys: &mut HashSet<String>,
    unavailable_keys: &mut HashSet<String>,
    issues: &mut Vec<String>,
) {
    let key = key.unwrap_or_default().trim();
    if key.is_empty() {
        issues.push(format!("{label} has no response-local key."));
    } else if !keys.insert(key.to_string()) {
        unavailable_keys.insert(key.to_string());
        issues.push(format!("{label} repeats response-local key `{key}`."));
    }
}

pub(super) fn integrated_from_response(
    draft_markdown: &str,
    provisional_assessment: &Assessment,
    response: &str,
) -> std::result::Result<IntegratedAnalysis, Vec<String>> {
    let object = store::parse_json_response(response).map_err(|error| vec![error.to_string()])?;
    let raw: RawIntegratedAnalysis =
        serde_json::from_value(Value::Object(object)).map_err(|error| {
            vec![format!(
                "JSON does not match the integrated analysis schema: {error}"
            )]
        })?;
    let RawIntegratedAnalysis {
        progress_summary,
        propositions,
        reasoning_moves,
        paragraph_coverage: raw_coverage,
        document_views: raw_document_views,
        argument_findings: raw_findings,
        views: raw_views,
        final_assessment,
        assessment_revisions,
    } = raw;

    let (partial, mut issues) =
        build_integrated_graph(propositions, reasoning_moves, draft_markdown);
    let graph_is_valid = issues.is_empty();

    let paragraph_coverage =
        resolve_paragraph_coverage(draft_markdown, raw_coverage, &partial, &mut issues);

    if raw_document_views.len() != DocumentViewKind::all().len() {
        issues.push(format!(
            "Expected exactly two document views, received {}.",
            raw_document_views.len()
        ));
    }
    let mut document_views = Vec::new();
    for (index, raw_view) in raw_document_views.into_iter().enumerate() {
        if DocumentViewKind::all().get(index).copied() != Some(raw_view.kind) {
            issues.push(format!("Document view {} is out of order.", index + 1));
        }
        document_views.push(DocumentView {
            kind: raw_view.kind,
            cause_sources: raw_view.cause_sources,
        });
    }

    let mut argument_findings = Vec::new();
    for (index, finding) in raw_findings.into_iter().enumerate() {
        let label = format!("argument finding {}", index + 1);
        if let Some(finding) = expand_finding(finding, &partial, &label, &mut issues) {
            argument_findings.push(finding);
        }
    }
    if graph_is_valid {
        issues.extend(
            ousia_argument_graph::argument_finding_errors(
                &partial.graph,
                &partial.inferences,
                draft_markdown,
                &argument_findings,
            )
            .iter()
            .map(|error| {
                integrated_validation_issue(
                    error,
                    &partial.inferences,
                    &partial.proposition_refs,
                    &partial.scheme_refs,
                )
            }),
        );
    }

    if raw_views.len() != CauseLens::all().len() {
        issues.push(format!(
            "Expected exactly four cause views, received {}.",
            raw_views.len()
        ));
    }
    let mut cause_views = Vec::new();
    for (index, view) in raw_views.into_iter().enumerate() {
        let label = format!("cause view {}", index + 1);
        if CauseLens::all().get(index).copied() != Some(view.cause) {
            issues.push(format!("{label} is out of order."));
        }
        cause_views.push(CauseView {
            cause: view.cause,
            proposition_ids: resolve_local_refs(
                &partial.proposition_refs,
                &partial.unavailable_local_keys,
                &view.proposition_keys,
                &format!("{label} propositions"),
                &mut issues,
            ),
            scheme_ids: resolve_local_refs(
                &partial.scheme_refs,
                &partial.unavailable_local_keys,
                &view.reasoning_move_keys,
                &format!("{label} reasoning moves"),
                &mut issues,
            ),
            related_missing_proposition_ids: resolve_missing_premise_refs(
                &partial,
                &view.related_missing_premises,
                &format!("{label} related missing premises"),
                &mut issues,
            ),
        });
    }

    let final_assessment = match final_assessment.as_object() {
        Some(value) => match store::assessment_from_json_response(value) {
            Ok(assessment) => Some(assessment),
            Err(error) => {
                issues.push(format!("`finalAssessment`: {error}"));
                None
            }
        },
        None => {
            issues.push("`finalAssessment` must be an object.".to_string());
            None
        }
    };
    if let Some(final_assessment) = &final_assessment {
        issues.extend(store::assessment_completion_issues(
            final_assessment,
            "finalAssessment",
        ));
        validate_assessment_paragraph_links(draft_markdown, final_assessment, &mut issues);
    }
    validate_presented_prose(
        &partial.graph,
        &document_views,
        &argument_findings,
        &mut issues,
    );
    deduplicate_validation_issues(&mut issues);
    if !issues.is_empty() {
        return Err(issues);
    }
    let final_assessment = final_assessment.expect("validated final assessment");

    let (assessment_revisions, revision_warnings) = resolve_revision_notes(
        draft_markdown,
        provisional_assessment,
        &final_assessment,
        assessment_revisions,
        &partial.proposition_refs,
        &partial.scheme_refs,
    );
    let mut analysis = DocumentArgumentAnalysis {
        graph: partial.graph,
        inferences: partial.inferences,
        document_views,
        argument_findings,
        cause_views,
    };
    analysis.validate(draft_markdown).map_err(|error| {
        vec![integrated_validation_issue(
            &error,
            &analysis.inferences,
            &partial.proposition_refs,
            &partial.scheme_refs,
        )]
    })?;
    // Validate references and missing-premise ownership before clearing coverage.
    let mut cleared_absent_cause_views = Vec::new();
    for view in &mut analysis.cause_views {
        if final_assessment.lenses[&view.cause].articulation
            == ousia_argument_graph::CauseArticulation::Absent
            && (!view.proposition_ids.is_empty()
                || !view.scheme_ids.is_empty()
                || !view.related_missing_proposition_ids.is_empty())
        {
            cleared_absent_cause_views.push(CauseView {
                cause: view.cause,
                proposition_ids: std::mem::take(&mut view.proposition_ids),
                scheme_ids: std::mem::take(&mut view.scheme_ids),
                related_missing_proposition_ids: std::mem::take(
                    &mut view.related_missing_proposition_ids,
                ),
            });
        }
    }
    let fallback = analysis
        .argument_findings
        .first()
        .map(|finding| finding.opening.clone())
        .unwrap_or_else(|| {
            "The draft's reasoning and explanatory structure have been checked.".to_string()
        });
    Ok(IntegratedAnalysis {
        analysis,
        final_assessment,
        assessment_revisions,
        revision_warnings,
        paragraph_coverage,
        cleared_absent_cause_views,
        progress_summary: bounded_progress_summary(Some(&progress_summary), &fallback),
        raw_response: String::new(),
        raw_responses: Vec::new(),
        repaired: false,
    })
}
