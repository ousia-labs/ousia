use super::*;
use edits::ParagraphEdit;
use instructions::instructions;
use ousia_inference::AppLanguage;
use proposals::plan_revision;

fn document() -> GuidedDocument {
    GuidedDocument::new(
        "An idea".into(),
        "Erster Gedanke über Räume.\n\nUne autre idée.\n\nKeep this.".into(),
    )
}

fn edit(id: &str, expected: &str, replacement: &str) -> ParagraphEdit {
    ParagraphEdit {
        kind: "replace".into(),
        paragraph_id: id.into(),
        expected: expected.into(),
        replacement: replacement.into(),
    }
}

fn movement(
    id: &str,
    expected: &str,
    target_id: &str,
    target_expected: &str,
    placement: edits::MovePlacement,
) -> edits::ParagraphMove {
    edits::ParagraphMove {
        paragraph_id: id.into(),
        expected: expected.into(),
        target_paragraph_id: target_id.into(),
        target_expected: target_expected.into(),
        placement,
    }
}

fn conversation() -> GuidedConversation {
    GuidedConversation {
        id: "guided".into(),
        document_id: "doc".into(),
        snapshot_id: "epoch".into(),
        messages: vec![],
        proposals: vec![],
        revealed_message_ids: vec![],
    }
}

#[test]
fn proposals_validate_unicode_boundaries_and_preserve_unaffected_paragraphs() {
    let doc = document();
    let next = edits::apply_operations(
        &doc,
        &[edit("p2", "Une autre idée.", "Une idée plus précise.")],
        &[],
    )
    .unwrap();
    assert_eq!(next.title, doc.title);
    assert_eq!(
        next.content,
        "Erster Gedanke über Räume.\n\nUne idée plus précise.\n\nKeep this."
    );
    assert_ne!(next.revision, doc.revision);
    assert_eq!(doc.content, document().content);
}

#[test]
fn edits_reject_unknown_duplicate_mismatched_and_invalid_blocks() {
    let doc = document();
    for proposal in [
        edit("p4", "", "x"),
        edit("p2", "Une", "x"),
        edit("p2", "Une autre idée.", "# Heading"),
        edit("title", "An idea", &"x".repeat(81)),
        edit("p2", "Une autre idée.", "Une autre idée."),
    ] {
        assert!(edits::apply_operations(&doc, &[proposal], &[]).is_err());
    }
    let proposal = edit("p2", "Une autre idée.", "x");
    assert!(edits::apply_operations(&doc, &[proposal.clone(), proposal], &[]).is_err());
}

#[test]
fn proposals_support_insertion_deletion_and_empty_documents() {
    let mut insert = edit("p2", "Une autre idée.", "Inserted.");
    insert.kind = "insert_after".into();
    let next = edits::apply_operations(
        &document(),
        &[insert, edit("p1", "Erster Gedanke über Räume.", "")],
        &[],
    )
    .unwrap();
    assert_eq!(next.content, "Une autre idée.\n\nInserted.\n\nKeep this.");
    let empty = GuidedDocument::new("".into(), "".into());
    assert_eq!(
        edits::apply_operations(&empty, &[edit("p1", "", "Start.")], &[])
            .unwrap()
            .content,
        "Start."
    );
}

#[test]
fn moves_reorder_unchanged_paragraphs_without_rewriting_them() {
    let doc = document();
    let next = edits::apply_operations(
        &doc,
        &[],
        &[movement(
            "p3",
            "Keep this.",
            "p1",
            "Erster Gedanke über Räume.",
            edits::MovePlacement::Before,
        )],
    )
    .unwrap();
    assert_eq!(
        next.content,
        "Keep this.\n\nErster Gedanke über Räume.\n\nUne autre idée."
    );
}

#[test]
fn paragraph_ids_disambiguate_repeated_text_during_moves() {
    let doc = GuidedDocument::new(
        "Idea".into(),
        "Left.\n\nRepeated.\n\nMiddle.\n\nRepeated.\n\nRight.".into(),
    );
    let next = edits::apply_operations(
        &doc,
        &[],
        &[movement(
            "p2",
            "Repeated.",
            "p5",
            "Right.",
            edits::MovePlacement::After,
        )],
    )
    .unwrap();
    assert_eq!(
        next.content,
        "Left.\n\nMiddle.\n\nRepeated.\n\nRight.\n\nRepeated."
    );
}

#[test]
fn multiple_moves_have_deterministic_order_and_adjacent_noops_are_rejected() {
    let doc = GuidedDocument::new("Idea".into(), "One.\n\nTwo.\n\nThree.\n\nFour.".into());
    let next = edits::apply_operations(
        &doc,
        &[],
        &[
            movement("p3", "Three.", "p1", "One.", edits::MovePlacement::After),
            movement("p4", "Four.", "p1", "One.", edits::MovePlacement::After),
        ],
    )
    .unwrap();
    assert_eq!(next.content, "One.\n\nFour.\n\nThree.\n\nTwo.");
    assert!(edits::apply_operations(
        &doc,
        &[],
        &[movement(
            "p2",
            "Two.",
            "p1",
            "One.",
            edits::MovePlacement::After,
        )],
    )
    .is_err());
}

#[test]
fn moves_reject_ambiguous_or_textually_changed_participants() {
    let doc = document();
    let valid = movement(
        "p3",
        "Keep this.",
        "p1",
        "Erster Gedanke über Räume.",
        edits::MovePlacement::Before,
    );
    let mut mismatch = valid.clone();
    mismatch.expected = "Different.".into();
    assert!(edits::apply_operations(&doc, &[], &[mismatch]).is_err());

    let self_move = movement(
        "p1",
        "Erster Gedanke über Räume.",
        "p1",
        "Erster Gedanke über Räume.",
        edits::MovePlacement::After,
    );
    assert!(edits::apply_operations(&doc, &[], &[self_move]).is_err());
    assert!(edits::apply_operations(&doc, &[], &[valid.clone(), valid.clone()]).is_err());

    let moving_destination = movement(
        "p1",
        "Erster Gedanke über Räume.",
        "p2",
        "Une autre idée.",
        edits::MovePlacement::After,
    );
    assert!(edits::apply_operations(&doc, &[], &[valid, moving_destination]).is_err());

    assert!(edits::apply_operations(
        &doc,
        &[edit("p1", "Erster Gedanke über Räume.", "Changed.")],
        &[movement(
            "p3",
            "Keep this.",
            "p1",
            "Erster Gedanke über Räume.",
            edits::MovePlacement::Before,
        )],
    )
    .is_err());
}

#[test]
fn a_move_can_share_a_proposal_with_an_unrelated_text_edit() {
    let doc = document();
    let next = edits::apply_operations(
        &doc,
        &[edit("p2", "Une autre idée.", "Une idée plus précise.")],
        &[movement(
            "p3",
            "Keep this.",
            "p1",
            "Erster Gedanke über Räume.",
            edits::MovePlacement::Before,
        )],
    )
    .unwrap();
    assert_eq!(
        next.content,
        "Keep this.\n\nErster Gedanke über Räume.\n\nUne idée plus précise."
    );
}

#[test]
fn text_edits_cannot_disguise_a_paragraph_swap() {
    let doc = GuidedDocument::new("Idea".into(), "First.\n\nSecond.".into());
    assert!(edits::apply_operations(
        &doc,
        &[
            edit("p1", "First.", "Second."),
            edit("p2", "Second.", "First."),
        ],
        &[],
    )
    .is_err());
}

#[test]
fn discussion_requires_a_message_and_can_have_no_edits() {
    assert!(edits::parse_reply(
        r#"{"message":"What is the trial meant to establish?","references":[],"edits":[],"moves":[]}"#,
        &document()
    )
    .is_ok());
    assert!(edits::parse_reply(
        r#"{"message":"","references":[],"edits":[],"moves":[]}"#,
        &document()
    )
    .is_err());
    assert!(edits::parse_reply(
        r#"{"message":"Ok","references":[],"edits":[],"moves":[],"apply":true}"#,
        &document()
    )
    .is_err());
}

#[test]
fn paragraph_references_are_source_bound_and_fully_declared() {
    let (_, _, references) = edits::parse_reply(
        r#"{"message":"Compare [p1–p2](ousia-ref:r1).","references":[{"id":"r1","paragraphIds":["p1","p2"]}],"edits":[],"moves":[]}"#,
        &document(),
    )
    .unwrap();
    assert_eq!(references.len(), 1);
    assert_eq!(references[0].document_revision, document().revision);
    assert_eq!(references[0].targets[0].paragraph_index, 0);
    assert_eq!(references[0].targets[1].text, "Une autre idée.");

    for invalid in [
        r#"{"message":"See [p9](ousia-ref:r1).","references":[{"id":"r1","paragraphIds":["p9"]}],"edits":[],"moves":[]}"#,
        r#"{"message":"See [p1](ousia-ref:r1).","references":[{"id":"r1","paragraphIds":["p1"]},{"id":"r1","paragraphIds":["p2"]}],"edits":[],"moves":[]}"#,
        r#"{"message":"See [p1](ousia-ref:r1).","references":[],"edits":[],"moves":[]}"#,
        r#"{"message":"See p1.","references":[{"id":"r1","paragraphIds":["p1"]}],"edits":[],"moves":[]}"#,
    ] {
        assert!(edits::parse_reply(invalid, &document()).is_err());
    }
}

#[test]
fn guided_voice_addresses_the_author_and_preserves_source_language() {
    for language in [
        AppLanguage::En,
        AppLanguage::De,
        AppLanguage::Fr,
        AppLanguage::Es,
    ] {
        let prompt = instructions(language);
        assert!(prompt.contains("Ousia editorial voice"));
        assert!(prompt.contains(&format!("message field in {}", language.name())));
        assert!(prompt.contains("Replacement passages preserve their source language"));
        assert!(prompt.contains("[saving discussion](ousia-ref:r1)"));
        assert!(prompt
            .contains("link short descriptive phrases, leaving surrounding explanation unlinked"));
        assert!(prompt.contains("Never show p1, p2, or another paragraph ID"));
        assert!(prompt.contains("target one or several supplied paragraph IDs"));
        assert!(!prompt.contains("Do not address a writer or reader"));
    }
}

#[test]
fn a_title_proposal_never_reformats_the_body() {
    let doc = GuidedDocument::new(
        "Before".into(),
        " A paragraph.\n\n\n\nAnother paragraph.\n".into(),
    );
    let next = edits::apply_operations(&doc, &[edit("title", "Before", "After")], &[]).unwrap();
    assert_eq!(next.content, doc.content);
}

fn proposed_state() -> GuidedConversation {
    let mut state = conversation();
    let edits = vec![edit("p3", "Keep this.", "Revised text.")];
    state.proposals.push(Proposal {
        id: "proposal".into(),
        message_id: "reply".into(),
        snapshot_id: "epoch".into(),
        before: document(),
        after: edits::apply_operations(&document(), &edits, &[]).unwrap(),
        edits,
        moves: vec![],
        status: ProposalStatus::Pending,
    });
    state
}

#[test]
fn revision_and_undo_are_idempotent_and_never_rebase_manual_work() {
    let mut state = proposed_state();
    let original = document();
    let later = GuidedDocument::new(original.title.clone(), "Manual work.".into());
    assert!(plan_revision(
        &mut state,
        &later,
        "proposal",
        RevisionAction::Keep,
        Some("epoch")
    )
    .is_err());
    assert_eq!(state.proposals[0].status, ProposalStatus::Pending);
    assert!(plan_revision(
        &mut state,
        &original,
        "proposal",
        RevisionAction::Keep,
        Some("newer")
    )
    .is_err());
    let accepted = plan_revision(
        &mut state,
        &original,
        "proposal",
        RevisionAction::Keep,
        Some("epoch"),
    )
    .unwrap()
    .unwrap();
    assert_eq!(state.proposals[0].status, ProposalStatus::Kept);
    assert!(state.can_undo(&accepted));
    assert!(plan_revision(
        &mut state,
        &accepted,
        "proposal",
        RevisionAction::Keep,
        Some("epoch")
    )
    .unwrap()
    .is_none());
    assert!(plan_revision(
        &mut state,
        &later,
        "proposal",
        RevisionAction::Undo,
        Some("epoch")
    )
    .is_err());
    assert!(!state.can_undo(&later));
    let undone = plan_revision(
        &mut state,
        &accepted,
        "proposal",
        RevisionAction::Undo,
        Some("epoch"),
    )
    .unwrap()
    .unwrap();
    assert_eq!(undone.revision, original.revision);
    assert!(plan_revision(
        &mut state,
        &undone,
        "proposal",
        RevisionAction::Undo,
        Some("epoch")
    )
    .unwrap()
    .is_none());
    assert_eq!(state.proposals[0].status, ProposalStatus::Undone);
}

#[test]
fn rejecting_a_proposal_does_not_create_a_document_write() {
    let mut state = proposed_state();
    assert!(plan_revision(
        &mut state,
        &document(),
        "proposal",
        RevisionAction::Reject,
        Some("epoch")
    )
    .unwrap()
    .is_none());
    assert_eq!(state.proposals[0].status, ProposalStatus::Rejected);
    assert!(plan_revision(
        &mut state,
        &document(),
        "proposal",
        RevisionAction::Reject,
        Some("epoch")
    )
    .unwrap()
    .is_none());
    assert!(plan_revision(
        &mut state,
        &document(),
        "proposal",
        RevisionAction::Keep,
        Some("epoch")
    )
    .is_err());
}

#[test]
fn loading_manual_changes_marks_pending_proposals_stale() {
    let mut state = proposed_state();
    proposals::mark_stale(&mut state, &document());
    assert_eq!(state.proposals[0].status, ProposalStatus::Pending);
    let changed = GuidedDocument::new("An idea".into(), "Manual changes.".into());
    proposals::mark_stale(&mut state, &changed);
    assert_eq!(state.proposals[0].status, ProposalStatus::Stale);
    assert!(plan_revision(
        &mut state,
        &changed,
        "proposal",
        RevisionAction::Keep,
        Some("epoch")
    )
    .is_err());
}

fn review_state(doc: &GuidedDocument, edits: Vec<ParagraphEdit>) -> GuidedConversation {
    let mut state = conversation();
    state.proposals = proposals::split(Proposal {
        id: "batch".into(),
        message_id: "reply".into(),
        snapshot_id: "epoch".into(),
        before: doc.clone(),
        after: edits::apply_operations(doc, &edits, &[]).unwrap(),
        edits,
        moves: vec![],
        status: ProposalStatus::Pending,
    })
    .unwrap();
    state
}

#[test]
fn individual_acceptance_tracks_duplicate_paragraphs_after_deletion_and_reload() {
    let original = GuidedDocument::new("Idea".into(), "Same.\n\nSame.\n\nLast.".into());
    let mut state = review_state(
        &original,
        vec![
            edit("p1", "Same.", ""),
            edit("p2", "Same.", "Second changed."),
            edit("p3", "Last.", "Last changed."),
        ],
    );
    let after = plan_revision(
        &mut state,
        &original,
        "batch:edit:0",
        RevisionAction::Keep,
        Some("epoch"),
    )
    .unwrap()
    .unwrap();
    assert_eq!(after.content, "Same.\n\nLast.");
    let sibling = state
        .proposals
        .iter()
        .find(|p| p.id == "batch:edit:1")
        .unwrap();
    assert_eq!(sibling.edits[0].paragraph_id, "p1");
    assert_eq!(sibling.status, ProposalStatus::Pending);
    assert_eq!(sibling.before.revision, after.revision);
    assert_eq!(sibling.after.content, "Second changed.\n\nLast.");

    let mut restored: GuidedConversation =
        serde_json::from_str(&serde_json::to_string(&state).unwrap()).unwrap();
    plan_revision(
        &mut restored,
        &after,
        "batch:edit:2",
        RevisionAction::Reject,
        Some("epoch"),
    )
    .unwrap();
    let final_doc = plan_revision(
        &mut restored,
        &after,
        "batch:edit:1",
        RevisionAction::Keep,
        Some("epoch"),
    )
    .unwrap()
    .unwrap();
    assert_eq!(final_doc.content, "Second changed.\n\nLast.");
    assert_eq!(restored.proposals.last().unwrap().id, "batch:edit:1");
    assert!(restored.can_undo(&final_doc));
}

#[test]
fn title_and_paragraph_edits_can_be_kept_out_of_order() {
    let original = GuidedDocument::new("Idea".into(), "First.\n\nSecond.".into());
    let mut state = review_state(
        &original,
        vec![
            edit("title", "Idea", "New title"),
            edit("p1", "First.", "One.\n\nTwo."),
            edit("p2", "Second.", "Last changed."),
        ],
    );
    let after_split = plan_revision(
        &mut state,
        &original,
        "batch:edit:1",
        RevisionAction::Keep,
        Some("epoch"),
    )
    .unwrap()
    .unwrap();
    let last = state
        .proposals
        .iter()
        .find(|p| p.id == "batch:edit:2")
        .unwrap();
    assert_eq!(last.edits[0].paragraph_id, "p3");
    let after_title = plan_revision(
        &mut state,
        &after_split,
        "batch:edit:0",
        RevisionAction::Keep,
        Some("epoch"),
    )
    .unwrap()
    .unwrap();
    assert_eq!(after_title.title, "New title");
    assert_eq!(after_title.content, "One.\n\nTwo.\n\nSecond.");
    let final_doc = plan_revision(
        &mut state,
        &after_title,
        "batch:edit:2",
        RevisionAction::Keep,
        Some("epoch"),
    )
    .unwrap()
    .unwrap();
    assert_eq!(final_doc.content, "One.\n\nTwo.\n\nLast changed.");
    assert_eq!(
        state
            .proposals
            .iter()
            .map(|p| p.id.as_str())
            .collect::<Vec<_>>(),
        vec!["batch:edit:1", "batch:edit:0", "batch:edit:2"]
    );
    for pair in state.proposals.windows(2) {
        assert_eq!(pair[0].after.revision, pair[1].before.revision);
    }
}

#[test]
fn unrelated_edits_and_undo_do_not_rebase_pending_reviews() {
    let original = GuidedDocument::new("Idea".into(), "First.\n\nSecond.".into());
    let mut state = review_state(
        &original,
        vec![
            edit("p1", "First.", "Changed."),
            edit("p2", "Second.", "Other."),
        ],
    );
    let manual = GuidedDocument::new("Idea".into(), "Manually changed.".into());
    assert!(plan_revision(
        &mut state,
        &manual,
        "batch:edit:0",
        RevisionAction::Keep,
        Some("epoch")
    )
    .is_err());
    let after = plan_revision(
        &mut state,
        &original,
        "batch:edit:0",
        RevisionAction::Keep,
        Some("epoch"),
    )
    .unwrap()
    .unwrap();
    plan_revision(
        &mut state,
        &after,
        "batch:edit:0",
        RevisionAction::Undo,
        Some("epoch"),
    )
    .unwrap();
    assert_eq!(state.proposals[0].status, ProposalStatus::Stale);
}
