use crate::document::GuidedDocument;
use crate::guided::edits::{apply_operations, source_blocks, ParagraphEdit};

fn replace(id: &str, expected: &str, replacement: &str) -> ParagraphEdit {
    ParagraphEdit {
        kind: "replace".into(),
        paragraph_id: id.into(),
        expected: expected.into(),
        replacement: replacement.into(),
    }
}

#[test]
fn revisions_preserve_subtitles_and_block_identifiers() {
    let doc = GuidedDocument::new("An idea".into(), "## A subtitle\n\nBody.".into());
    let next = apply_operations(
        &doc,
        &[replace("p1", "## A subtitle", "## A **clearer** subtitle")],
        &[],
    )
    .unwrap();
    assert_eq!(next.content, "## A **clearer** subtitle\n\nBody.");
    let blocks = source_blocks(&next);
    assert_eq!(blocks[0]["id"], "p1");
    assert_eq!(blocks[1]["id"], "p2");
    assert_eq!(blocks[1]["text"], "Body.");
}

#[test]
fn revisions_can_add_and_remove_subtitle_blocks() {
    let doc = GuidedDocument::new("An idea".into(), "Before.\n\nBody.\n\nAfter.".into());
    let next = apply_operations(
        &doc,
        &[replace("p2", "Body.", "## A subtitle\n\nBody.")],
        &[],
    )
    .unwrap();
    assert_eq!(next.content, "Before.\n\n## A subtitle\n\nBody.\n\nAfter.");
    let ordinary =
        apply_operations(&next, &[replace("p2", "## A subtitle", "A subtitle")], &[]).unwrap();
    assert_eq!(ordinary.content, "Before.\n\nA subtitle\n\nBody.\n\nAfter.");
}

#[test]
fn revisions_reject_other_headings_and_embedded_subtitle_starts() {
    let doc = GuidedDocument::new("An idea".into(), "## A subtitle\n\nBody.".into());
    for replacement in [
        "# Title",
        "### Smaller",
        "Text\n## Subtitle",
        "##No space",
        "Text\n- List",
        "```code",
    ] {
        assert!(
            apply_operations(&doc, &[replace("p1", "## A subtitle", replacement)], &[]).is_err()
        );
    }
    assert!(apply_operations(
        &doc,
        &[replace("p1", "Wrong source", "## New subtitle")],
        &[]
    )
    .is_err());
}
