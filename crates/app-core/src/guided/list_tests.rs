use crate::document::GuidedDocument;
use crate::guided::edits::{apply_operations, source_blocks, ParagraphEdit};

fn replace(expected: &str, replacement: &str) -> ParagraphEdit {
    ParagraphEdit { kind: "replace".into(), paragraph_id: "p2".into(),
        expected: expected.into(), replacement: replacement.into() }
}

#[test]
fn revisions_preserve_list_structure_and_one_block_identity() {
    let source = "- **First**\n- Second\n  \n  More detail.\n  \n  3. Nested\n  4. Another";
    let doc = GuidedDocument::new("Lists".into(), format!("Before.\n\n{source}\n\nAfter."));
    let replacement = source.replace("Second", "Clearer second");
    let next = apply_operations(&doc, &[replace(source, &replacement)], &[]).unwrap();
    let blocks = source_blocks(&next);
    assert_eq!(blocks.as_array().unwrap().len(), 3);
    assert_eq!(blocks[1]["id"], "p2");
    assert_eq!(blocks[1]["text"], replacement);
    assert_eq!(blocks[2]["text"], "After.");
}

#[test]
fn revisions_can_create_switch_and_remove_lists() {
    let doc = GuidedDocument::new("Lists".into(), "Before.\n\nTwo ideas.\n\nAfter.".into());
    let bullets = apply_operations(&doc, &[replace("Two ideas.", "- First\n- Second")], &[]).unwrap();
    let numbered = apply_operations(&bullets, &[replace("- First\n- Second", "3. First\n4. Second")], &[]).unwrap();
    let plain = apply_operations(&numbered, &[replace("3. First\n4. Second", "First\n\nSecond")], &[]).unwrap();
    assert_eq!(plain.content, "Before.\n\nFirst\n\nSecond\n\nAfter.");
}

#[test]
fn revisions_reject_mixed_root_blocks_and_unsupported_list_contents() {
    let doc = GuidedDocument::new("Lists".into(), "Before.\n\nOriginal.".into());
    for replacement in ["Text\n- Item", "## Heading\n- Item", "- Item\n1. Other", "- Item\nPlain outside",
        "- Item\n  ```code", "- Item\n  > Quote", "- Item\n  ### Heading"] {
        assert!(apply_operations(&doc, &[replace("Original.", replacement)], &[]).is_err(), "{replacement}");
    }
}
