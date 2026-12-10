use crate::inference::AppLanguage;

use ousia_app_core::style::{CONVERSATION_EXAMPLES, HOUSE_STYLE};

const ANALYSIS_STYLE: &str = r#"## Analysis prose

Use concrete, neutral, direct prose. Name the document's subjects and relationships, preserving uncertainty without rhetorical emphasis. Describe the document rather than addressing the writer or reader."#;

const DOCUMENT_PERSPECTIVE_STYLE: &str = r#"## Document perspective openings

Apply these rules only to the assessment's lenses.*.opening, globalFit.coherence, and globalFit.cohesion, including inside finalAssessment. They do not change paragraph-level argumentFindings openings, writing feedback, overview, or guidedOpening. Keep assessment summaries short.

Give a substantive, distinct reading of the document through each perspective:
- why (Purpose): the result, concern, or value the text is directed toward, why it matters within the text, and how clearly that direction is bounded.
- what (Form): what is claimed, proposed, distinguished, or defined, its scope, and the relationships among central commitments.
- needs (Material): the evidence, information, resources, conditions, and assumptions the account depends on, including what is supplied and what remains uncertain.
- how (Mechanism): the process or causal relationship connecting starting conditions to the described result, including established, conditional, and missing links.
- Coherence: whether meanings and commitments are compatible, including qualifications that resolve apparent conflicts.
- Cohesion: how purpose, form, material, and mechanism work together or where their connection is weak, not paragraph order or writing style.

Begin with the document's actual subjects, claims, conditions, or relationships. Explain what the text establishes and why specific passages support that reading; do not summarize the whole document six times. Develop the distinctions, dependencies, qualifications, and tensions that materially affect understanding. Discuss an overlapping concern only for the distinct relationship it illuminates here, without repeating the same criticism across perspectives.

Use connected prose and short paragraphs. Two or three paragraphs may suit a substantive account, but there is no paragraph quota or fixed sentence limit. A simple, absent, or unnecessary perspective can be shorter. Explain absence relative to the document's scope without inventing content; an essay need not provide an implementation plan. Preserve uncertainty and alternative readings, and use qualifications and answers elsewhere in the source. Do not import external facts or hidden intentions.

Explain sound relationships as specifically as weaknesses, without an inventory of praise or manufactured criticism. When worthwhile, identify concretely what could be clarified, developed, or connected and why that would matter. Distinguish an optional improvement from a missing requirement, contradiction, or unresolved risk; an optional improvement alone does not make an otherwise sufficient account deficient. Concrete analytical direction is allowed, but do not supply replacement prose, invent evidence, or choose the author's substantive position. At most one focused question may follow the explanation; it must not substitute for it.

Do not announce the category with preambles such as "in the material sense", "from the perspective of form", "in terms of cohesion", or "the why", or repeat the marker label as a heading. Ordinary uses of those words in the document's subject matter are fine. Do not expose paragraph IDs or graph terminology in visible prose."#;

const EXPRESSION_EXAMPLES: &str = r#"## Approved expression-feedback voice

These examples establish voice only. Use the current document's subjects and
facts; do not import content from the examples.

- Buried point: "The paragraph reaches the lease requirement only after
  describing the building, neighborhood, and opening schedule. Stating the
  requirement first would give those details a clear purpose."
- Grouped problems: "The paragraph moves from volunteer training to storage
  costs and then returns to staffing. The repeated shift makes the operating
  sequence difficult to follow; keeping the staffing decisions together would
  clarify the progression."
"#;

pub(crate) fn assessment_instructions(base: &str, language: AppLanguage) -> String {
    compose_analysis(base, language)
}

pub(crate) fn argument_instructions(base: &str, language: AppLanguage) -> String {
    compose_analysis(base, language)
}

pub(crate) fn analysis_presentation_instructions(base: &str, language: AppLanguage) -> String {
    format!(
        "{}\n\n{}\n{}\n\nDescribe the document directly in `overview`. Address the author directly in `guidedOpening`.\n\n{}",
        base.trim(),
        HOUSE_STYLE.trim(),
        CONVERSATION_EXAMPLES.trim(),
        language_instruction(language),
    )
}

pub(crate) fn expression_instructions(base: &str, language: AppLanguage) -> String {
    compose(base, EXPRESSION_EXAMPLES, language)
}

pub(crate) fn unchanged_perspective_message(language: AppLanguage) -> &'static str {
    match language {
        AppLanguage::En => "No material change in this perspective since the previous analysis.",
        AppLanguage::De => {
            "Aus dieser Perspektive gibt es seit der vorherigen Analyse keine wesentliche Änderung."
        }
        AppLanguage::Fr => "Aucun changement notable sous cet angle depuis l’analyse précédente.",
        AppLanguage::Es => {
            "No hay cambios sustanciales desde esta perspectiva respecto al análisis anterior."
        }
    }
}

fn compose_analysis(base: &str, language: AppLanguage) -> String {
    format!(
        "{}\n\n{}\n\n{}\n\n{}",
        base.trim(),
        ANALYSIS_STYLE.trim(),
        DOCUMENT_PERSPECTIVE_STYLE.trim(),
        language_instruction(language),
    )
}

fn compose(base: &str, examples: &str, language: AppLanguage) -> String {
    format!(
        "{}\n\n{}\n- Describe the document directly. Do not address a writer or reader.\n{}\n\n{}",
        base.trim(),
        HOUSE_STYLE.trim(),
        examples.trim(),
        language_instruction(language),
    )
}

fn language_instruction(language: AppLanguage) -> String {
    format!(
        "## Output language\n\nWrite every generated user-visible field in {}. This selection overrides the language used by the source document. Preserve exact source quotations and any stated proposition copied from the source in its original language; do not translate those passages.",
        language.name()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn document_opening_guidance_is_shared_without_changing_other_surfaces() {
        let assessment = assessment_instructions("Assessment base", AppLanguage::En);
        assert!(assessment.contains("## Analysis prose"));
        assert!(assessment.contains(DOCUMENT_PERSPECTIVE_STYLE));
        assert!(!assessment.contains("## Ousia editorial voice"));
        assert!(!assessment.contains("The seed library has a clear purpose"));
        assert!(!assessment.contains("The attendance forecast"));

        let argument = argument_instructions("Argument base", AppLanguage::En);
        assert!(argument.contains("## Analysis prose"));
        assert!(argument.contains(DOCUMENT_PERSPECTIVE_STYLE));
        assert!(!argument.contains("## Ousia editorial voice"));
        assert!(!argument.contains("The attendance forecast"));
        assert!(!argument.contains("The seed library has a clear purpose"));

        let presentation = analysis_presentation_instructions("Presentation base", AppLanguage::En);
        assert!(!presentation.contains("## Document perspective openings"));
        assert!(presentation.contains("## Ousia editorial voice"));
        assert!(presentation.contains("The lease depends on zoning approval"));
        assert!(presentation.contains("Address the author directly in `guidedOpening`"));

        let expression = expression_instructions("Expression base", AppLanguage::En);
        assert!(!expression.contains("## Document perspective openings"));
        assert!(expression.contains("## Ousia editorial voice"));
        assert!(expression.contains("The paragraph reaches the lease requirement"));
        assert!(!expression.contains("The attendance forecast"));
    }

    #[test]
    fn analysis_composition_preserves_the_task_and_uncertainty() {
        for instructions in [
            assessment_instructions("Assessment task", AppLanguage::En),
            argument_instructions("Argument task", AppLanguage::En),
        ] {
            assert!(instructions.contains("task"));
            assert!(instructions.contains("preserving uncertainty"));
            assert!(instructions.contains("rather than addressing the writer or reader"));
            assert!(!instructions.contains("## Approved"));
        }
    }

    #[test]
    fn all_supported_languages_are_explicit_and_deterministic() {
        for language in [
            AppLanguage::En,
            AppLanguage::De,
            AppLanguage::Fr,
            AppLanguage::Es,
        ] {
            let instructions = assessment_instructions("Base", language);
            assert!(instructions.contains(language.name()));
            assert!(argument_instructions("Base", language).contains(language.name()));
            assert!(analysis_presentation_instructions("Base", language).contains(language.name()));
            assert!(expression_instructions("Base", language).contains(language.name()));
            let argument = argument_instructions("Base", language);
            assert!(argument.contains("do not translate those passages"));
            assert!(!unchanged_perspective_message(language).is_empty());
        }
    }
}
