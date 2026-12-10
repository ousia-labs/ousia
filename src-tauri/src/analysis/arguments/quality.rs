use super::*;

pub(crate) fn quality_gate_extraction(
    draft_markdown: &str,
    provisional_assessment: &Assessment,
    integrated_response: &str,
) -> Result<ArgumentExtraction> {
    let integrated =
        integrated_from_response(draft_markdown, provisional_assessment, integrated_response)
            .map_err(|issues| anyhow!(issues.join("; ")))?;
    Ok(ArgumentExtraction {
        analysis: integrated.analysis,
        final_assessment: integrated.final_assessment,
        assessment_revisions: integrated.assessment_revisions,
        revision_warnings: integrated.revision_warnings,
        paragraph_coverage: integrated.paragraph_coverage,
        repaired: false,
        draft_hash: paths::draft_hash(draft_markdown),
        raw_argument_response: integrated_response.trim().to_string(),
        raw_integrated_responses: vec![integrated_response.trim().to_string()],
        raw_diagnostic_response: String::new(),
        diagnostic_progress_summary: integrated.progress_summary,
        argument_repaired: false,
        diagnostic_repaired: false,
    })
}
