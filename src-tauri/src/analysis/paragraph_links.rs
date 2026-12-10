use anyhow::{anyhow, Result};

use crate::analysis::source_paragraphs::source_paragraphs;
use crate::document::types::{ParagraphReference, ParagraphReferenceTarget};

const TARGET_PREFIX: &str = "](ousia-paragraph:";

pub(crate) struct ParagraphLinkedContent {
    pub text: String,
    pub references: Vec<ParagraphReference>,
}

pub(crate) fn resolve_paragraph_links(
    markdown: &str,
    source_text: &str,
    document_revision: &str,
) -> Result<ParagraphLinkedContent> {
    let links = parse_opening_paragraph_links(markdown).map_err(anyhow::Error::msg)?;
    let paragraphs = source_paragraphs(source_text);
    let mut text = String::with_capacity(markdown.len());
    let mut cursor = 0;
    let mut references = Vec::new();
    for (index, link) in links.iter().enumerate() {
        let paragraph = paragraphs
            .iter()
            .find(|paragraph| paragraph.id == link.paragraph_id)
            .ok_or_else(|| {
                anyhow!(
                    "Paragraph link references unknown target `{}`.",
                    link.paragraph_id
                )
            })?;
        let id = format!("opening-ref-{}", index + 1);
        text.push_str(&markdown[cursor..link.destination_start]);
        text.push_str(&format!("ousia-ref:{id}"));
        cursor = link.destination_end;
        references.push(ParagraphReference {
            id,
            document_revision: document_revision.to_string(),
            targets: vec![ParagraphReferenceTarget {
                paragraph_id: format!("p{}", paragraph.index + 1),
                paragraph_index: paragraph.index,
                text: paragraph.text.to_string(),
            }],
        });
    }
    text.push_str(&markdown[cursor..]);
    Ok(ParagraphLinkedContent { text, references })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OpeningParagraphLink {
    pub label: String,
    pub paragraph_id: String,
    pub link_start: usize,
    pub link_end: usize,
    pub destination_start: usize,
    pub destination_end: usize,
}

pub(crate) fn parse_opening_paragraph_links(
    text: &str,
) -> Result<Vec<OpeningParagraphLink>, String> {
    let mut links = Vec::new();
    let mut cursor = 0;
    while let Some(relative) = text[cursor..].find(TARGET_PREFIX) {
        let marker_start = cursor + relative;
        let Some(label_start) = text[..marker_start].rfind('[') else {
            return Err("Opening paragraph link has no label.".to_string());
        };
        let target_start = marker_start + TARGET_PREFIX.len();
        let Some(relative_end) = text[target_start..].find(')') else {
            return Err("Opening paragraph link is not closed.".to_string());
        };
        let target_end = target_start + relative_end;
        let paragraph_id = &text[target_start..target_end];
        let valid_id = paragraph_id
            .strip_prefix("paragraph-")
            .is_some_and(|number| {
                !number.is_empty() && number.chars().all(|character| character.is_ascii_digit())
            });
        if !valid_id {
            return Err(format!(
                "Opening paragraph link uses invalid target `{paragraph_id}`."
            ));
        }
        let label = text[label_start + 1..marker_start].trim();
        if label.len() < 8 || !label.chars().any(char::is_whitespace) {
            return Err("Opening paragraph links need descriptive prose labels.".to_string());
        }
        links.push(OpeningParagraphLink {
            label: label.to_string(),
            paragraph_id: paragraph_id.to_string(),
            link_start: label_start,
            link_end: target_end + 1,
            destination_start: marker_start + 2,
            destination_end: target_end,
        });
        cursor = target_end + 1;
    }
    if text.matches("ousia-paragraph:").count() != links.len() {
        return Err("Opening paragraph links must use Markdown link syntax.".to_string());
    }
    Ok(links)
}

pub(crate) fn strip_opening_paragraph_links(text: &str) -> String {
    let Ok(links) = parse_opening_paragraph_links(text) else {
        return text.to_string();
    };
    let mut plain = String::with_capacity(text.len());
    let mut cursor = 0;
    for link in links {
        plain.push_str(&text[cursor..link.link_start]);
        plain.push_str(&link.label);
        cursor = link.link_end;
    }
    plain.push_str(&text[cursor..]);
    plain
}

pub(crate) fn assessment_without_paragraph_links(
    mut assessment: crate::analysis::types::Assessment,
) -> crate::analysis::types::Assessment {
    for lens in assessment.lenses.values_mut() {
        lens.opening = strip_opening_paragraph_links(&lens.opening);
    }
    assessment.global_fit.coherence =
        strip_opening_paragraph_links(&assessment.global_fit.coherence);
    assessment.global_fit.cohesion = strip_opening_paragraph_links(&assessment.global_fit.cohesion);
    assessment
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_descriptive_inline_paragraph_links() {
        let text = "[The commute has not been tested.](ousia-paragraph:paragraph-3)";
        let links = parse_opening_paragraph_links(text).unwrap();
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].label, "The commute has not been tested.");
        assert_eq!(links[0].paragraph_id, "paragraph-3");
        assert_eq!(links[0].link_start, 0);
        assert_eq!(links[0].link_end, text.len());
        assert_eq!(
            &text[links[0].destination_start..links[0].destination_end],
            "ousia-paragraph:paragraph-3"
        );
    }

    #[test]
    fn rejects_internal_labels_and_malformed_targets() {
        assert!(parse_opening_paragraph_links("See [p3](ousia-paragraph:paragraph-3).").is_err());
        assert!(parse_opening_paragraph_links(
            "[The commute remains untested.](ousia-paragraph:p3)"
        )
        .is_err());
    }

    #[test]
    fn strips_link_markup_without_removing_explanatory_prose() {
        let text =
            "The issue is that [the commute has not been tested.](ousia-paragraph:paragraph-3)";
        assert_eq!(
            strip_opening_paragraph_links(text),
            "The issue is that the commute has not been tested."
        );
    }

    #[test]
    fn resolved_links_capture_revision_and_distinguish_repeated_paragraphs() {
        let source = "Café.\n\nRepeated.\n\nRepeated.";
        let markdown = "[The later repetition adds no reason](ousia-paragraph:paragraph-3).";
        let content = resolve_paragraph_links(markdown, source, "source-hash").unwrap();
        assert_eq!(
            content.text,
            "[The later repetition adds no reason](ousia-ref:opening-ref-1)."
        );
        assert_eq!(content.references.len(), 1);
        let reference = &content.references[0];
        assert_eq!(reference.document_revision, "source-hash");
        assert_eq!(reference.targets[0].paragraph_id, "p3");
        assert_eq!(reference.targets[0].paragraph_index, 2);
        assert_eq!(reference.targets[0].text, "Repeated.");
    }

    #[test]
    fn unlinked_prose_stays_unchanged_and_unknown_targets_fail() {
        let plain = resolve_paragraph_links("No citations here.", "", "hash").unwrap();
        assert_eq!(plain.text, "No citations here.");
        assert!(plain.references.is_empty());
        assert!(resolve_paragraph_links(
            "[The later repetition adds no reason](ousia-paragraph:paragraph-3)",
            "One paragraph.",
            "hash"
        )
        .is_err());
    }
}
