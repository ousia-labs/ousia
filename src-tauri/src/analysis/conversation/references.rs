use anyhow::Result;

use crate::analysis::paragraph_links::resolve_paragraph_links;
pub(super) use crate::analysis::paragraph_links::ParagraphLinkedContent as OpeningContent;
use crate::analysis::types::FeedbackItem;

pub(super) fn opening_content(
    item: &FeedbackItem,
    source_text: &str,
    document_revision: &str,
) -> Result<OpeningContent> {
    resolve_paragraph_links(&item.finding, source_text, document_revision)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::types::{
        AnalysisLayer, FeedbackDependencies, FeedbackScope, FeedbackStatus,
    };

    #[test]
    fn opening_references_preserve_explanatory_prose_as_the_link_label() {
        let source = "An opening.\n\nProductivity should become shared leisure, not unemployment.";
        let item = FeedbackItem {
            id: "how".into(),
            snapshot_id: "snapshot".into(),
            scope: FeedbackScope::Document,
            layer: AnalysisLayer::Cause,
            document_kind: None,
            argument_kind: None,
            expression_kind: None,
            cause: Some(crate::analysis::types::CauseLens::How),
            finding: "[The opening names the proposal without defining it.](ousia-paragraph:paragraph-1) It also [does not explain how productivity becomes shared leisure.](ousia-paragraph:paragraph-2)".into(),
            explanation: String::new(),
            question: None,
            risk: None,
            verification_mode: None,
            rank: 1,
            status: FeedbackStatus::Active,
            anchor: None,
            dependencies: FeedbackDependencies::default(),
            created_at: "created".into(),
            updated_at: "created".into(),
        };

        let content = opening_content(&item, source, "revision").unwrap();

        assert_eq!(
            content.text,
            "[The opening names the proposal without defining it.](ousia-ref:opening-ref-1) It also [does not explain how productivity becomes shared leisure.](ousia-ref:opening-ref-2)"
        );
        assert_eq!(content.references.len(), 2);
        assert_eq!(content.references[0].targets[0].paragraph_index, 0);
        assert_eq!(content.references[1].targets[0].paragraph_index, 1);
        assert_eq!(
            content.references[1].targets[0].text,
            "Productivity should become shared leisure, not unemployment."
        );
    }
}
