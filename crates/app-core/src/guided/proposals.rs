use std::collections::HashMap;

use anyhow::{anyhow, bail, Result};

use super::{edits, GuidedConversation, GuidedDocument, Proposal, ProposalStatus, RevisionAction};

fn reviewable(proposal: &Proposal) -> bool {
    matches!(
        proposal.status,
        ProposalStatus::Pending | ProposalStatus::Stale
    )
}

pub fn mark_stale(state: &mut GuidedConversation, current: &GuidedDocument) {
    for proposal in &mut state.proposals {
        if proposal.status == ProposalStatus::Pending
            && proposal.before.revision != current.revision
        {
            proposal.status = ProposalStatus::Stale;
        }
    }
}

pub fn split(proposal: Proposal) -> Result<Vec<Proposal>> {
    if proposal.edits.len() + usize::from(!proposal.moves.is_empty()) <= 1 {
        return Ok(vec![proposal]);
    }
    let mut result = Vec::new();
    let operations = proposal
        .edits
        .iter()
        .enumerate()
        .map(|(index, edit)| (format!("edit:{index}"), vec![edit.clone()], Vec::new()))
        .chain(
            (!proposal.moves.is_empty())
                .then(|| ("moves".to_string(), Vec::new(), proposal.moves.clone())),
        );
    for (suffix, edits, moves) in operations {
        let (after, _) = edits::apply_operations_with_mapping(&proposal.before, &edits, &moves)?;
        if after.revision == proposal.before.revision {
            continue;
        }
        result.push(Proposal {
            id: format!("{}:{suffix}", proposal.id),
            edits,
            moves,
            after,
            ..proposal.clone()
        });
    }
    Ok(result)
}

fn rebase(
    proposal: &Proposal,
    current: &GuidedDocument,
    mapping: &HashMap<String, String>,
) -> Result<Proposal> {
    let mut next = proposal.clone();
    let remap = |id: &mut String| -> Result<()> {
        if id != "title" {
            *id = mapping
                .get(id)
                .cloned()
                .ok_or_else(|| anyhow!("guided.documentChanged"))?;
        }
        Ok(())
    };
    for edit in &mut next.edits {
        remap(&mut edit.paragraph_id)?;
    }
    for movement in &mut next.moves {
        remap(&mut movement.paragraph_id)?;
        remap(&mut movement.target_paragraph_id)?;
    }
    next.before = current.clone();
    next.after = edits::apply_operations(current, &next.edits, &next.moves)?;
    Ok(next)
}

pub fn plan_revision(
    state: &mut GuidedConversation,
    current: &GuidedDocument,
    proposal_id: &str,
    action: RevisionAction,
    selected_snapshot: Option<&str>,
) -> Result<Option<GuidedDocument>> {
    let index = state
        .proposals
        .iter()
        .position(|p| p.id == proposal_id)
        .ok_or_else(|| anyhow!("guided.invalidProposal"))?;
    let proposal = &state.proposals[index];
    match action {
        RevisionAction::Keep => {
            if proposal.status == ProposalStatus::Kept {
                return Ok(None);
            }
            if selected_snapshot != Some(proposal.snapshot_id.as_str())
                || state.snapshot_id != proposal.snapshot_id
            {
                bail!("guided.analysisChanged");
            }
            if proposal.status != ProposalStatus::Pending
                || proposal.before.revision != current.revision
            {
                bail!("guided.documentChanged");
            }
            let (after, mapping) =
                edits::apply_operations_with_mapping(current, &proposal.edits, &proposal.moves)?;
            if after.revision == current.revision {
                bail!("guided.invalidProposal");
            }
            let message_id = proposal.message_id.clone();
            for sibling in &mut state.proposals {
                if sibling.id == proposal_id || sibling.status != ProposalStatus::Pending {
                    continue;
                }
                if sibling.message_id == message_id && sibling.before.revision == current.revision {
                    match rebase(sibling, &after, &mapping) {
                        Ok(next) => *sibling = next,
                        Err(_) => sibling.status = ProposalStatus::Stale,
                    }
                } else {
                    sibling.status = ProposalStatus::Stale;
                }
            }
            // Application order is also the order used by undo and marker remapping.
            let mut kept = state.proposals.remove(index);
            kept.after = after.clone();
            kept.status = ProposalStatus::Kept;
            state.proposals.push(kept);
            Ok(Some(after))
        }
        RevisionAction::Undo => {
            if proposal.status == ProposalStatus::Undone {
                return Ok(None);
            }
            if proposal.status != ProposalStatus::Kept
                || proposal.after.revision != current.revision
                || state
                    .proposals
                    .iter()
                    .rposition(|p| p.status == ProposalStatus::Kept)
                    != Some(index)
            {
                bail!("guided.undoConflict");
            }
            let before = proposal.before.clone();
            state.proposals[index].status = ProposalStatus::Undone;
            for sibling in &mut state.proposals {
                if sibling.status == ProposalStatus::Pending {
                    sibling.status = ProposalStatus::Stale;
                }
            }
            Ok(Some(before))
        }
        RevisionAction::Reject => {
            if proposal.status == ProposalStatus::Rejected {
                return Ok(None);
            }
            if !reviewable(proposal) {
                bail!("guided.invalidProposal");
            }
            state.proposals[index].status = ProposalStatus::Rejected;
            Ok(None)
        }
    }
}
