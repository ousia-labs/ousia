use super::*;

pub(super) fn assessment_field_changes(
    initial: &Assessment,
    final_assessment: &Assessment,
) -> Vec<AssessmentFieldChange> {
    let initial = serde_json::to_value(store::normalize_assessment(
        crate::analysis::paragraph_links::assessment_without_paragraph_links(initial.clone()),
    ))
    .expect("assessment serializes");
    let final_assessment = serde_json::to_value(store::normalize_assessment(
        crate::analysis::paragraph_links::assessment_without_paragraph_links(
            final_assessment.clone(),
        ),
    ))
    .expect("assessment serializes");
    let mut changes = Vec::new();
    collect_assessment_changes("", &initial, &final_assessment, &mut changes);
    changes.retain(|change| {
        !change.path.ends_with("/lens") && !change.path.ends_with("/recommendedLens")
    });
    changes.sort_by(|left, right| left.path.cmp(&right.path));
    changes
}

fn collect_assessment_changes(
    path: &str,
    before: &serde_json::Value,
    after: &serde_json::Value,
    output: &mut Vec<AssessmentFieldChange>,
) {
    match (before, after) {
        (serde_json::Value::Object(before), serde_json::Value::Object(after)) => {
            let mut keys = before
                .keys()
                .chain(after.keys())
                .cloned()
                .collect::<Vec<_>>();
            keys.sort();
            keys.dedup();
            for key in keys {
                let next = format!("{path}/{}", key.replace('~', "~0").replace('/', "~1"));
                match (before.get(&key), after.get(&key)) {
                    (Some(before), Some(after)) => {
                        collect_assessment_changes(&next, before, after, output)
                    }
                    (before, after) => output.push(AssessmentFieldChange {
                        path: next,
                        before: before.cloned().unwrap_or(serde_json::Value::Null),
                        after: after.cloned().unwrap_or(serde_json::Value::Null),
                    }),
                }
            }
        }
        _ if before != after => output.push(AssessmentFieldChange {
            path: path.to_string(),
            before: before.clone(),
            after: after.clone(),
        }),
        _ => {}
    }
}

pub(super) fn write_analysis_debug_report(
    app: &AppHandle,
    report: &AnalysisDebugReport,
) -> Result<()> {
    let dir = paths::app_dir(app)?
        .join("analysis-debug")
        .join(&report.run_id);
    std::fs::create_dir_all(&dir)?;
    let json_path = dir.join("report.json");
    crate::analysis::recording::atomic_write(&json_path, &serde_json::to_vec_pretty(report)?)?;

    let mut markdown = format!(
        "# Analysis Debug Report\n\n- Run: `{}`\n- Outcome: {}\n- Document/branch: `{}`\n- Source hash: `{}`\n- Provider/model: `{}` / `{}`\n- Language: `{}`\n- Elapsed: {:.2}s\n- Assessment repair: {}\n- Integrated repair: {}\n- Assessment changes: {}\n- Revision warnings: {}\n\n",
        report.run_id,
        report.outcome,
        report.document_id,
        report.source_hash,
        report.provenance.provider.as_str(),
        report.provenance.model,
        report.language.as_str(),
        report.elapsed_ms as f64 / 1000.0,
        report.assessment_repaired,
        report.integrated_analysis_repaired,
        report.assessment_changes.len(),
        report.revision_warnings.len(),
    );
    if report.assessment_changes.is_empty() {
        markdown.push_str("The provisional assessment was unchanged.\n");
    } else {
        markdown.push_str("## Assessment Changes\n\n");
        for change in &report.assessment_changes {
            markdown.push_str(&format!(
                "- `{}`: `{}` -> `{}`\n",
                change.path,
                compact_json(&change.before),
                compact_json(&change.after)
            ));
        }
    }
    if !report.assessment_revisions.is_empty() {
        markdown.push_str("\n## Model Revision Notes\n\n");
        for note in &report.assessment_revisions {
            markdown.push_str(&format!(
                "- {} ({})\n",
                note.explanation.trim(),
                note.fields.join(", ")
            ));
        }
    }
    if !report.revision_warnings.is_empty() {
        markdown.push_str("\n## Revision Warnings\n\n");
        for warning in &report.revision_warnings {
            markdown.push_str(&format!("- {warning}\n"));
        }
    }
    append_paragraph_coverage_report(&mut markdown, &report.source, &report.paragraph_coverage);
    markdown.push_str("\nComplete assessments, graph, findings, source, and raw responses are in `report.json`.\n");
    let markdown_path = dir.join("report.md");
    crate::analysis::recording::atomic_write(&markdown_path, markdown.as_bytes())?;
    eprintln!("[analysis-debug] Report: {}", markdown_path.display());
    Ok(())
}

pub(super) fn append_paragraph_coverage_report(
    markdown: &mut String,
    source: &str,
    coverage: &[argument_extract::ParagraphCoverage],
) {
    markdown.push_str("\n## Paragraph Coverage\n\nThese links are model-reported coverage, not proof of complete or faithful reconstruction.\n\n");
    for entry in coverage {
        let role = if entry.role == argument_extract::CoverageRole::UnrepresentedReasoning {
            "**Unrepresented reasoning**".to_string()
        } else {
            format!("{:?}", entry.role)
        };
        let excerpt = source
            .get(entry.source_span.start..entry.source_span.end)
            .unwrap_or("[invalid source span]");
        let references = entry
            .proposition_ids
            .iter()
            .chain(&entry.scheme_ids)
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        markdown.push_str(&format!(
            "- `{}`: {}\n  Source: {}\n  Graph: {}\n",
            entry.paragraph_id,
            role,
            compact_json(&serde_json::json!(excerpt)),
            if references.is_empty() {
                "none"
            } else {
                &references
            },
        ));
        if !entry.note.is_empty() {
            markdown.push_str(&format!("  Note: {}\n", entry.note.replace('\n', " ")));
        }
    }
}

fn compact_json(value: &serde_json::Value) -> String {
    let value = serde_json::to_string(value).unwrap_or_else(|_| "null".to_string());
    const LIMIT: usize = 160;
    if value.chars().count() <= LIMIT {
        return value;
    }
    let mut compact = value.chars().take(LIMIT).collect::<String>();
    compact.push_str("...");
    compact
}
