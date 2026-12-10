use super::*;

pub(super) fn format_repair_prompt(
    instruction: &str,
    previous: &str,
    issues: &[String],
    task: &str,
) -> String {
    let mut prompt = instruction.to_string();
    prompt.push_str("\n\nIssues to fix:");
    for issue in issues {
        prompt.push_str("\n- ");
        prompt.push_str(issue);
    }
    prompt.push_str("\n\nPrevious candidate:\n```json\n");
    prompt.push_str(previous.trim());
    prompt.push_str("\n```\n\n");
    prompt.push_str(task);
    prompt
}

pub(super) fn integrated_request(
    prompt: String,
    language: crate::inference::AppLanguage,
    draft_markdown: &str,
) -> Result<TurnRequest> {
    let source_scaled_budget = 12_288usize.saturating_add(draft_markdown.len() / 2);
    let max_output_tokens = source_scaled_budget.clamp(12_288, 49_152) as u32;
    Ok(TurnRequest {
        instructions: feedback_style::argument_instructions(
            INTEGRATED_ANALYSIS_BASE_INSTRUCTIONS,
            language,
        ),
        messages: vec![TurnMessage::user(prompt)],
        max_output_tokens,
        reasoning_effort: ReasoningEffort::High,
        output: TurnOutput::JsonSchema {
            schema: integrated_json_schema(),
        },
    })
}

#[cfg(test)]
pub(super) fn integrated_prompt(
    draft_markdown: &str,
    provisional_assessment: &Assessment,
    include_revision_notes: bool,
) -> Result<String> {
    Ok(format!(
        "{INTEGRATED_ANALYSIS_PROMPT}\n\n{}",
        integrated_repair_context(
            draft_markdown,
            provisional_assessment,
            include_revision_notes,
        )?
    ))
}

pub(super) fn integrated_repair_context(
    draft_markdown: &str,
    provisional_assessment: &Assessment,
    include_revision_notes: bool,
) -> Result<String> {
    let mut assessment = serde_json::to_value(provisional_assessment)?;
    if let Some(lenses) = assessment.get_mut("lenses").and_then(Value::as_object_mut) {
        for lens in lenses.values_mut() {
            if let Some(lens) = lens.as_object_mut() {
                lens.remove("lens");
            }
        }
    }
    if let Some(global_fit) = assessment
        .get_mut("globalFit")
        .and_then(Value::as_object_mut)
    {
        global_fit.remove("recommendedLens");
    }
    Ok(format!(
        "Revision reporting requested: {include_revision_notes}\n\nProvisional assessment:\n{}\n\nComplete draft with application-owned paragraph labels:\n{}",
        serde_json::to_string_pretty(&assessment)?,
        indexed_draft(draft_markdown)
    ))
}
