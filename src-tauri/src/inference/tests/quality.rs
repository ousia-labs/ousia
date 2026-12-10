use crate::inference::{codex, InferenceExecutor};
use anyhow::{anyhow, Context, Result};
use std::{
    env,
    fmt::Write,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[derive(serde::Deserialize)]
struct CalibratedFeedbackPair {
    name: String,
    before: String,
    after: String,
    review: String,
}

fn calibrated_feedback_pairs() -> Vec<CalibratedFeedbackPair> {
    serde_json::from_str(include_str!(
        "../../../tests/fixtures/calibrated_feedback_pairs.json"
    ))
    .unwrap()
}

#[test]
fn calibration_fixtures_have_distinct_revisions_and_review_criteria() {
    let pairs = calibrated_feedback_pairs();
    assert_eq!(pairs.len(), 8);
    let mut names = std::collections::HashSet::new();
    for pair in pairs {
        assert!(names.insert(pair.name));
        assert!(!pair.before.trim().is_empty());
        assert!(!pair.after.trim().is_empty());
        assert_ne!(pair.before, pair.after);
        assert!(!pair.review.trim().is_empty());
    }
}

#[tokio::test]
#[ignore = "requires an explicit report path, model, reasoning depth and signed-in Ousia app data"]
async fn real_calibrated_feedback_gate() -> Result<()> {
    let report_path = PathBuf::from(env::var("OUSIA_CALIBRATION_REPORT")?);
    let runtime = codex::CodexInference::new(
        PathBuf::from(env::var("OUSIA_CALIBRATION_APP_DATA")?),
        Some(codex::OpenAiSelection {
            model: env::var("OUSIA_CALIBRATION_MODEL")?,
            reasoning_effort: env::var("OUSIA_CALIBRATION_REASONING_EFFORT")?,
        }),
    );
    let result = async {
        let executor = tokio::time::timeout(Duration::from_secs(60), runtime.executor()).await??;
        run_calibrated_feedback_gate(&InferenceExecutor::from_codex(executor), &report_path).await
    }
    .await;
    runtime.shutdown().await;
    result
}

async fn run_calibrated_feedback_gate(
    executor: &InferenceExecutor,
    report_path: &Path,
) -> Result<()> {
    let mut report = format!("# Calibrated Feedback Quality Review\n\nProvider: {:?}\n\nStructural validation is automatic; the semantic criteria below require review.\n\n", executor.provenance());
    write_system_report(report_path, &report)?;
    let filter = env::var("OUSIA_CALIBRATION_FILTER").unwrap_or_default();
    for pair in calibrated_feedback_pairs()
        .into_iter()
        .filter(|pair| pair.name.starts_with(&filter))
    {
        writeln!(report, "## {}\n\n{}\n", pair.name, pair.review)?;
        for (revision, draft) in [("before", pair.before), ("after", pair.after)] {
            let name = format!("{} / {revision}", pair.name);
            eprintln!("[calibration] {name}");
            writeln!(report, "### {revision}\n\n{draft}\n")?;
            write_system_report(report_path, &report)?;
            let started = Instant::now();
            let result = tokio::time::timeout(Duration::from_secs(900), async {
                let (assessment, raw, repaired) =
                    crate::analysis::assessment::quality_gate_assessment(executor, &draft).await?;
                let state = crate::analysis::types::AssessmentState {
                    document_id: name.clone(),
                    current_draft_hash: crate::storage::paths::draft_hash(&draft),
                    current_assessment_run_id: None,
                    assessment_draft_hash: Some(crate::storage::paths::draft_hash(&draft)),
                    assessment_provenance: Some(executor.provenance()),
                    assessment_language: Some(executor.language()),
                    dirty_since_assessment: false,
                    lenses: assessment.lenses,
                    global_fit: assessment.global_fit,
                };
                let extraction = crate::analysis::arguments::quality_gate_extract_current(
                    executor, &draft, &state,
                )
                .await?;
                Ok::<_, anyhow::Error>((raw, repaired, extraction))
            })
            .await
            .map_err(|_| anyhow!("Calibration case exceeded 15 minutes"))
            .and_then(|result| result);
            let (raw, assessment_repaired, extraction) = match result {
                Ok(value) => value,
                Err(error) => {
                    return Err(record_system_failure(
                        report_path,
                        &mut report,
                        &name,
                        "assessment or diagnostics (including truncation)",
                        error,
                    ))
                }
            };
            writeln!(report, "- Elapsed: {:.2}s\n- Assessment repair: {}\n- Extraction repair: {}\n- Diagnostics repair: {}\n",
                started.elapsed().as_secs_f64(), assessment_repaired, extraction.argument_repaired, extraction.diagnostic_repaired)?;
            append_raw_report(&mut report, "Assessment", &raw)?;
            append_raw_report(
                &mut report,
                "Argument extraction",
                &extraction.raw_argument_response,
            )?;
            append_raw_report(
                &mut report,
                "Diagnostics",
                &extraction.raw_diagnostic_response,
            )?;
            append_raw_report(
                &mut report,
                "Validated findings",
                &serde_json::to_string_pretty(&extraction.analysis.argument_findings)?,
            )?;
            write_system_report(report_path, &report)?;
        }
    }
    Ok(())
}

fn append_raw_report(report: &mut String, title: &str, raw: &str) -> Result<()> {
    writeln!(report, "<details>")?;
    writeln!(report, "<summary>{title}</summary>\n")?;
    writeln!(report, "```json")?;
    writeln!(report, "{}", raw.trim())?;
    writeln!(report, "```\n")?;
    writeln!(report, "</details>\n")?;
    Ok(())
}

fn write_system_report(path: &Path, report: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, report).with_context(|| format!("Could not write {}", path.display()))
}

fn record_system_failure(
    report_path: &Path,
    report: &mut String,
    name: &str,
    stage: &str,
    error: anyhow::Error,
) -> anyhow::Error {
    let detail = report_line(&format!("{error:#}"));
    let _ = writeln!(report, "**Failed during {stage}:** {detail}\n");
    let _ = write_system_report(report_path, report);
    error.context(format!("{name} {stage} failed"))
}

fn report_line(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}
