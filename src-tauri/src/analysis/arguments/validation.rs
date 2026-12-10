use super::*;

pub(super) fn resolve_paragraph_coverage(
    source: &str,
    raw: Vec<RawParagraphCoverage>,
    partial: &PartialArgumentAnalysis,
    issues: &mut Vec<String>,
) -> Vec<ParagraphCoverage> {
    let paragraphs = source_paragraphs(source);
    let mut seen = HashSet::new();
    let mut coverage = Vec::new();
    for entry in raw {
        let label = format!("paragraph coverage `{}`", entry.paragraph_id);
        let Some(paragraph) = paragraphs.iter().find(|p| p.id == entry.paragraph_id) else {
            issues.push(format!("{label} references an unknown paragraph."));
            continue;
        };
        if !seen.insert(entry.paragraph_id.clone()) {
            issues.push(format!("{label} repeats a paragraph."));
            continue;
        }
        let proposition_ids = resolve_local_refs(
            &partial.proposition_refs,
            &partial.unavailable_local_keys,
            &entry.proposition_keys,
            &label,
            issues,
        );
        let scheme_ids = resolve_local_refs(
            &partial.scheme_refs,
            &partial.unavailable_local_keys,
            &entry.reasoning_move_keys,
            &label,
            issues,
        );
        let has_links = !entry.proposition_keys.is_empty() || !entry.reasoning_move_keys.is_empty();
        if entry.role == CoverageRole::Represented {
            if !has_links {
                issues.push(format!(
                    "{label} is represented but has no graph references."
                ));
            }
        } else {
            if has_links {
                issues.push(format!(
                    "{label} has graph references but its role is not represented."
                ));
            }
            if entry.note.trim().is_empty() {
                issues.push(format!(
                    "{label} needs an explanation for its unlinked paragraph."
                ));
            }
        }
        coverage.push(ParagraphCoverage {
            paragraph_id: entry.paragraph_id,
            source_span: SourceSpan::new(paragraph.start, paragraph.end),
            role: entry.role,
            proposition_ids,
            scheme_ids,
            note: entry.note.trim().to_string(),
        });
    }
    for paragraph in paragraphs {
        if !seen.contains(&paragraph.id) {
            issues.push(format!("Paragraph coverage is missing `{}`.", paragraph.id));
        }
    }
    coverage.sort_by_key(|entry| entry.source_span.start);
    coverage
}

pub(super) fn integrated_validation_issue(
    error: &AnalysisValidationError,
    inferences: &[ArgumentInference],
    proposition_refs: &HashMap<String, NodeId>,
    scheme_refs: &HashMap<String, NodeId>,
) -> String {
    let mut issue = format!("Integrated argument analysis is invalid: {error}");
    if let AnalysisValidationError::InvalidUnsupportedClaim { proposition_id, .. } = error {
        if let Some((key, _)) = proposition_refs
            .iter()
            .find(|(_, id)| *id == proposition_id)
        {
            issue.push_str(&format!(
                ". Response-local proposition key: `{key}` ({proposition_id})."
            ));
        }
        for inference in inferences
            .iter()
            .filter(|inference| inference.conclusion_id == *proposition_id)
        {
            if let Some((key, _)) = scheme_refs
                .iter()
                .find(|(_, id)| **id == inference.scheme_id)
            {
                issue.push_str(&format!(
                    " Incoming response-local reasoning move: `{key}` ({}).",
                    inference.scheme_id
                ));
            }
        }
    }
    issue
}

pub(super) fn resolve_local_ref(
    refs: &HashMap<String, NodeId>,
    unavailable_keys: &HashSet<String>,
    key: &str,
    label: &str,
    issues: &mut Vec<String>,
) -> Option<NodeId> {
    if unavailable_keys.contains(key.trim()) {
        return None;
    }
    match refs.get(key) {
        Some(id) => Some(id.clone()),
        None => {
            issues.push(format!("{label} references unknown key `{key}`."));
            None
        }
    }
}

pub(super) fn resolve_local_refs(
    refs: &HashMap<String, NodeId>,
    unavailable_keys: &HashSet<String>,
    keys: &[String],
    label: &str,
    issues: &mut Vec<String>,
) -> Vec<NodeId> {
    let mut seen = HashSet::new();
    keys.iter()
        .filter_map(|key| {
            if !seen.insert(key) {
                issues.push(format!("{label} repeats key `{key}`."));
                return None;
            }
            resolve_local_ref(refs, unavailable_keys, key, label, issues)
        })
        .collect()
}

pub(super) fn deduplicate_validation_issues(issues: &mut Vec<String>) {
    let mut seen = HashSet::new();
    issues.retain(|issue| seen.insert(issue.clone()));
}

pub(super) fn resolve_revision_notes(
    source: &str,
    initial: &Assessment,
    final_assessment: &Assessment,
    notes: Vec<RawAssessmentRevisionNote>,
    proposition_refs: &HashMap<String, NodeId>,
    scheme_refs: &HashMap<String, NodeId>,
) -> (Vec<AssessmentRevisionNote>, Vec<String>) {
    let before = serde_json::to_value(store::normalize_assessment(
        crate::analysis::paragraph_links::assessment_without_paragraph_links(initial.clone()),
    ))
    .expect("assessment serializes");
    let after = serde_json::to_value(store::normalize_assessment(
        crate::analysis::paragraph_links::assessment_without_paragraph_links(
            final_assessment.clone(),
        ),
    ))
    .expect("assessment serializes");
    let mut changed = Vec::new();
    collect_changed_paths("", &before, &after, &mut changed);
    changed.retain(|path| !path.ends_with("/lens") && !path.ends_with("/recommendedLens"));

    let mut warnings = Vec::new();
    let mut covered = HashSet::new();
    let mut resolved = Vec::new();
    for (index, note) in notes.into_iter().enumerate() {
        let label = format!("revision note {}", index + 1);
        if note.explanation.trim().is_empty() {
            warnings.push(format!("{label} has no explanation."));
        }
        if note.source_anchors.is_empty() {
            warnings.push(format!("{label} has no source reference."));
        }
        let fields = changed
            .iter()
            .filter(|path| note.scope.contains_path(path))
            .cloned()
            .collect::<Vec<_>>();
        if fields.is_empty() {
            warnings.push(format!(
                "{label} references unchanged assessment scope `{}`.",
                note.scope.as_str()
            ));
        } else {
            covered.extend(fields.iter().cloned());
        }
        for anchor in &note.source_anchors {
            if anchor.trim().is_empty() || !source.contains(anchor) {
                warnings.push(format!("{label} has an invalid source reference."));
            }
        }
        for key in &note.proposition_keys {
            if !proposition_refs.contains_key(key) {
                warnings.push(format!(
                    "{label} references unknown proposition key `{key}`."
                ));
            }
        }
        for key in &note.reasoning_move_keys {
            if !scheme_refs.contains_key(key) {
                warnings.push(format!(
                    "{label} references unknown reasoning-move key `{key}`."
                ));
            }
        }
        resolved.push(AssessmentRevisionNote {
            scope: note.scope,
            fields,
            explanation: note.explanation,
            source_anchors: note.source_anchors,
            proposition_keys: note.proposition_keys,
            reasoning_move_keys: note.reasoning_move_keys,
        });
    }
    for path in changed {
        if !covered.contains(&path) {
            warnings.push(format!(
                "Changed assessment field `{path}` has no revision note."
            ));
        }
    }
    (resolved, warnings)
}

pub(super) fn collect_changed_paths(
    path: &str,
    before: &Value,
    after: &Value,
    output: &mut Vec<String>,
) {
    match (before, after) {
        (Value::Object(before), Value::Object(after)) => {
            let keys = before.keys().chain(after.keys()).collect::<HashSet<_>>();
            for key in keys {
                let next = format!("{path}/{}", key.replace('~', "~0").replace('/', "~1"));
                match (before.get(key), after.get(key)) {
                    (Some(before), Some(after)) => {
                        collect_changed_paths(&next, before, after, output)
                    }
                    _ => output.push(next),
                }
            }
        }
        _ if before != after => output.push(path.to_string()),
        _ => {}
    }
}

pub(super) fn validate_assessment_paragraph_links(
    source: &str,
    assessment: &Assessment,
    issues: &mut Vec<String>,
) {
    let paragraph_ids = source_paragraphs(source)
        .into_iter()
        .map(|paragraph| paragraph.id)
        .collect::<HashSet<_>>();
    let mut inspect = |label: &str, opening: &str| {
        match crate::analysis::paragraph_links::parse_opening_paragraph_links(opening) {
            Ok(links) => {
                if links.len() > 3 {
                    issues.push(format!("{label} uses more than three paragraph links."));
                }
                for link in links {
                    if !paragraph_ids.contains(&link.paragraph_id) {
                        issues.push(format!(
                            "{label} references unknown paragraph target `{}`.",
                            link.paragraph_id
                        ));
                    }
                }
            }
            Err(error) => issues.push(format!("{label}: {error}")),
        }
    };

    for cause in CauseLens::all() {
        if let Some(lens) = assessment.lenses.get(&cause) {
            inspect(&format!("`{cause}` opening"), &lens.opening);
        }
    }
    inspect("Coherence opening", &assessment.global_fit.coherence);
    inspect("Cohesion opening", &assessment.global_fit.cohesion);
}

pub(super) fn validate_presented_prose(
    graph: &ArgumentGraph,
    _document_views: &[DocumentView],
    argument_findings: &[ArgumentFinding],
    issues: &mut Vec<String>,
) {
    let mut inspect = |label: String, value: &str| {
        let leaks_graph_id = graph
            .nodes
            .iter()
            .any(|node| value.contains(node.id().as_str()));
        let leaks_diagnostic_heading = ["Stated reasons", "Claimed conclusion", "Why this matters"]
            .iter()
            .any(|heading| value.contains(heading));
        let lower = value.to_lowercase();
        let leaks_graph_terms = ["the graph", "scheme-", "proposition-", "missing-"]
            .iter()
            .any(|term| lower.contains(term));
        if leaks_graph_id || leaks_diagnostic_heading || leaks_graph_terms {
            issues.push(format!(
                "{label} exposes internal graph or diagnostic terminology."
            ));
        }
    };

    for (index, finding) in argument_findings.iter().enumerate() {
        let label = format!("argument finding {}", index + 1);
        inspect(format!("{label} opening"), &finding.opening);
    }
}
