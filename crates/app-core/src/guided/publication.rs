use super::{
    context::PreparedTurn, execution::CompletedTurn, proposals, GuidedConversation, GuidedMessage,
    Proposal, ProposalStatus,
};
use crate::document::GuidedDocument;
use anyhow::{bail, Result};
use ousia_inference::{AppLanguage, InferenceProvenance};

pub fn supersede(state: &mut GuidedConversation) {
    for p in &mut state.proposals {
        if matches!(p.status, ProposalStatus::Pending | ProposalStatus::Stale) {
            p.status = ProposalStatus::Superseded;
        }
    }
}

pub fn begin_epoch(state: &mut GuidedConversation, snapshot_id: &str) {
    if state.snapshot_id != snapshot_id {
        supersede(state);
        state.snapshot_id = snapshot_id.into();
    }
}

pub fn store_opening(
    state: &mut GuidedConversation,
    snapshot_id: &str,
    opening: &str,
    provenance: &InferenceProvenance,
    language: AppLanguage,
    timestamp: &str,
) -> Result<()> {
    if opening.trim().is_empty() {
        bail!("A prepared Guided opening cannot be empty.");
    }
    begin_epoch(state, snapshot_id);
    let id = format!("opening:{snapshot_id}");
    if !state.messages.iter().any(|m| m.id == id) {
        state.messages.push(GuidedMessage {
            id,
            role: "assistant".into(),
            text: opening.into(),
            references: vec![],
            snapshot_id: snapshot_id.into(),
            origin: "analysis_update".into(),
            timestamp: timestamp.into(),
            provenance: Some(provenance.clone()),
            language: Some(language),
        });
    }
    Ok(())
}

pub struct Publication {
    pub conversation: GuidedConversation,
    pub duplicate: bool,
}

/// Pure commit plan. Hosts call under their storage lock with fresh state, then write atomically.
pub fn apply(
    latest: &GuidedConversation,
    current: &GuidedDocument,
    prepared: &PreparedTurn,
    completed: &CompletedTurn,
    timestamp: &str,
) -> Result<Publication> {
    if latest.snapshot_id != prepared.snapshot_id
        || latest.document_id != prepared.document_id
        || latest.id != prepared.focus.id
    {
        bail!("guided.analysisChanged");
    }
    if latest.contains_reply(&prepared.request.user_message_id) {
        return Ok(Publication {
            conversation: latest.clone(),
            duplicate: true,
        });
    }
    let mut state = latest.clone();
    let reply_id = format!("reply:{}", prepared.request.user_message_id);
    state.messages.push(GuidedMessage {
        id: prepared.request.user_message_id.clone(),
        role: "user".into(),
        text: prepared.user_text.clone(),
        references: vec![],
        snapshot_id: prepared.snapshot_id.clone(),
        origin: "conversation_turn".into(),
        timestamp: timestamp.into(),
        provenance: None,
        language: None,
    });
    state.messages.push(GuidedMessage {
        id: reply_id.clone(),
        role: "assistant".into(),
        text: completed.reply.message.clone(),
        references: completed.references.clone(),
        snapshot_id: prepared.snapshot_id.clone(),
        origin: "conversation_turn".into(),
        timestamp: timestamp.into(),
        provenance: Some(completed.provenance.clone()),
        language: Some(prepared.language),
    });
    if !completed.reply.edits.is_empty() || !completed.reply.moves.is_empty() {
        supersede(&mut state);
        state.proposals.extend(proposals::split(Proposal {
            id: uuid::Uuid::new_v4().to_string(),
            message_id: reply_id.clone(),
            snapshot_id: prepared.snapshot_id.clone(),
            before: prepared.document.clone(),
            after: completed.after.clone(),
            edits: completed.reply.edits.clone(),
            moves: completed.reply.moves.clone(),
            status: if current.revision == prepared.document.revision {
                ProposalStatus::Pending
            } else {
                ProposalStatus::Stale
            },
        })?);
    }
    Ok(Publication {
        conversation: state,
        duplicate: false,
    })
}
