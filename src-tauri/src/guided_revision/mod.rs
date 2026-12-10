use ousia_app_core::guided::{context, execution, publication};
pub(crate) use ousia_app_core::guided::{edits, proposals};
mod executor;
pub use ousia_app_core::document::GuidedDocument;
#[cfg(test)]
use ousia_app_core::guided::instructions::instructions;
pub use ousia_app_core::guided::{GuidedConversation, Proposal, ProposalStatus, RevisionAction};
#[cfg(test)]
mod characterization;
mod storage;
#[cfg(test)]
mod tests;

use anyhow::{anyhow, bail, Result};
use rusqlite::Connection;
use serde::Serialize;
use serde_json::json;
use tauri::AppHandle;
use uuid::Uuid;

use crate::document;
#[cfg(test)]
use crate::document::types::ParagraphReference;
use crate::inference::{AppLanguage, Cancellation, InferenceProvenance, InferenceService};
use crate::storage::{db, paths};
use crate::{analysis, conversation};
use edits::{ParagraphEdit, ParagraphMove};
#[cfg(test)]
pub(crate) use ousia_app_core::guided::GuidedMessage;
use proposals::plan_revision;
pub(crate) use storage::read_document;
pub(crate) use storage::recover;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuidedState {
    pub conversation: Option<GuidedConversation>,
    pub document: GuidedDocument,
    pub can_undo: bool,
}

pub(crate) struct ExternalProposal<'a> {
    pub document_id: &'a str,
    pub snapshot_id: &'a str,
    pub message_id: &'a str,
    pub before: GuidedDocument,
    pub current_revision: &'a str,
    pub after: GuidedDocument,
    pub edits: Vec<ParagraphEdit>,
    pub moves: Vec<ParagraphMove>,
}

fn view(conversation: Option<GuidedConversation>, document: GuidedDocument) -> GuidedState {
    let can_undo = conversation
        .as_ref()
        .is_some_and(|state| state.can_undo(&document));
    GuidedState {
        conversation,
        document,
        can_undo,
    }
}

fn validate_epoch(conn: &Connection, id: &str, snapshot: &str) -> Result<()> {
    let selected: Option<String> = conn.query_row(
        "SELECT current_analysis_snapshot_id FROM documents WHERE id = ?",
        [id],
        |row| row.get(0),
    )?;
    if selected.as_deref() != Some(snapshot) {
        bail!("guided.analysisChanged");
    }
    Ok(())
}

fn state_for_epoch(conn: &Connection, id: &str, snapshot: &str) -> Result<GuidedConversation> {
    let mut state = storage::read(conn, id)?.unwrap_or_else(|| GuidedConversation {
        id: Uuid::new_v4().to_string(),
        document_id: id.into(),
        snapshot_id: snapshot.into(),
        messages: vec![],
        proposals: vec![],
        revealed_message_ids: vec![],
    });
    publication::begin_epoch(&mut state, snapshot);
    Ok(state)
}

pub(crate) fn store_epoch(conn: &Connection, id: &str, snapshot: &str) -> Result<()> {
    if storage::read(conn, id)?.is_some() {
        storage::write(conn, &state_for_epoch(conn, id, snapshot)?)?;
    }
    Ok(())
}

pub(crate) fn store_prepared_opening(
    conn: &Connection,
    document_id: &str,
    snapshot_id: &str,
    opening: &str,
    provenance: &InferenceProvenance,
    language: AppLanguage,
    timestamp: &str,
) -> Result<()> {
    let mut state = state_for_epoch(conn, document_id, snapshot_id)?;
    publication::store_opening(
        &mut state,
        snapshot_id,
        opening,
        provenance,
        language,
        timestamp,
    )?;
    storage::write(conn, &state)?;
    let mut cycle = conversation::begin(conn, document_id, snapshot_id)?;
    cycle.opening(
        ousia_app_core::conversation::Focus::guided(&state.id),
        &format!("opening:{snapshot_id}"),
        opening,
    )?;
    conversation::write(conn, &cycle)
}

pub fn begin_epoch(app: &AppHandle, id: &str, snapshot: &str) -> Result<GuidedState> {
    document::with_lock(id, || {
        recover(app, id)?;
        let conn = db::open_db(app)?;
        validate_epoch(&conn, id, snapshot)?;
        let state = state_for_epoch(&conn, id, snapshot)?;
        storage::write(&conn, &state)?;
        Ok(view(Some(state), storage::read_document(app, id)?))
    })
}

pub fn load(app: &AppHandle, id: &str) -> Result<GuidedState> {
    document::with_lock(id, || {
        recover(app, id)?;
        let conn = db::open_db(app)?;
        let current = storage::read_document(app, id)?;
        let mut state = storage::read(&conn, id)?;
        if let Some(state) = &mut state {
            proposals::mark_stale(state, &current);
            storage::write(&conn, state)?;
        }
        Ok(view(state, current))
    })
}

pub(crate) fn proposal_outcomes(
    conn: &Connection,
    id: &str,
    snapshot: &str,
) -> Result<serde_json::Value> {
    Ok(storage::read(conn, id)?
        .filter(|s| s.snapshot_id == snapshot)
        .map(|s| context::proposal_outcomes(&s))
        .unwrap_or_else(|| json!([])))
}

pub(crate) fn append_external_proposal(
    conn: &Connection,
    proposal: ExternalProposal<'_>,
) -> Result<()> {
    let ExternalProposal {
        document_id,
        snapshot_id,
        message_id,
        before,
        current_revision,
        after,
        edits,
        moves,
    } = proposal;
    if edits.is_empty() && moves.is_empty() {
        return Ok(());
    }
    let mut state = storage::read(conn, document_id)?.unwrap_or_else(|| GuidedConversation {
        id: Uuid::new_v4().to_string(),
        document_id: document_id.to_string(),
        snapshot_id: snapshot_id.to_string(),
        messages: Vec::new(),
        proposals: Vec::new(),
        revealed_message_ids: Vec::new(),
    });
    if state.snapshot_id != snapshot_id {
        bail!("guided.analysisChanged");
    }
    publication::supersede(&mut state);
    let status = if current_revision == before.revision {
        ProposalStatus::Pending
    } else {
        ProposalStatus::Stale
    };
    state.proposals.extend(proposals::split(Proposal {
        id: Uuid::new_v4().to_string(),
        message_id: message_id.to_string(),
        snapshot_id: snapshot_id.to_string(),
        before,
        after,
        edits,
        moves,
        status,
    })?);
    storage::write(conn, &state)
}

pub fn mark_revealed(app: &AppHandle, id: &str, message_id: &str) -> Result<()> {
    document::with_lock(id, || {
        recover(app, id)?;
        let conn = db::open_db(app)?;
        let mut state = storage::read(&conn, id)?.ok_or_else(|| anyhow!("guided.notStarted"))?;
        if state
            .messages
            .iter()
            .any(|message| message.id == message_id && message.role == "assistant")
            && !state.revealed_message_ids.iter().any(|id| id == message_id)
        {
            state.revealed_message_ids.push(message_id.into());
            storage::write(&conn, &state)?;
        }
        Ok(())
    })
}

pub fn revision(
    app: &AppHandle,
    id: &str,
    proposal_id: &str,
    action: RevisionAction,
) -> Result<GuidedState> {
    document::with_lock(id, || {
        recover(app, id)?;
        let conn = db::open_db(app)?;
        let mut state = storage::read(&conn, id)?.ok_or_else(|| anyhow!("guided.notStarted"))?;
        let current = storage::read_document(app, id)?;
        let selected: Option<String> = conn.query_row(
            "SELECT current_analysis_snapshot_id FROM documents WHERE id = ?",
            [id],
            |row| row.get(0),
        )?;
        let next = plan_revision(
            &mut state,
            &current,
            proposal_id,
            action,
            selected.as_deref(),
        )?;
        if let Some(next) = next {
            storage::commit(
                app,
                id,
                storage::Operation {
                    before: current,
                    after: next.clone(),
                    conversation: state.clone(),
                },
            )?;
            Ok(view(Some(state), next))
        } else {
            storage::write(&conn, &state)?;
            Ok(view(Some(state), current))
        }
    })
}

pub async fn continue_turn(
    app: &AppHandle,
    inference: &InferenceService,
    id: &str,
    snapshot_id: &str,
    request_id: &str,
    input: &str,
    cancellation: &Cancellation,
) -> Result<GuidedState> {
    context::validate_input(request_id, input)?;
    let _lease = ousia_app_core::conversation::TurnLease::acquire(id)?;
    let initial = load(app, id)?;
    let state = initial
        .conversation
        .ok_or_else(|| anyhow!("guided.notStarted"))?;
    if state.snapshot_id != snapshot_id {
        bail!("guided.analysisChanged");
    }
    if state.contains_reply(request_id) {
        return load(app, id);
    }
    let stored = analysis::load_selected_snapshot_for_conversation(app, id, snapshot_id)?;
    let checkpoint = analysis::conversation_checkpoint(&stored);
    let executor = inference
        .executor()
        .await?
        .with_cancellation(cancellation.clone());
    let conn = db::open_db(app)?;
    let cycle = conversation::load(&conn, id, snapshot_id)?;
    drop(conn);
    let prepared = context::prepare(
        context::TurnContext {
            state: &state,
            document: &initial.document,
            checkpoint: &checkpoint,
            cycle: &cycle,
            language: executor.language(),
        },
        request_id,
        input,
    )?;
    let completed = execution::generate(&executor, &prepared, cancellation).await?;
    let result = executor.publish(|| {
        document::with_lock(id, || {
            recover(app, id)?;
            let mut conn = db::open_db(app)?;
            validate_epoch(&conn, id, snapshot_id)?;
            let latest = storage::read(&conn, id)?.ok_or_else(|| anyhow!("guided.notStarted"))?;
            let current = storage::read_document(app, id)?;
            let publication =
                publication::apply(&latest, &current, &prepared, &completed, &paths::now_iso())?;
            if publication.duplicate {
                return Ok(());
            }
            let tx = conn.transaction()?;
            storage::write(&tx, &publication.conversation)?;
            let mut cycle = conversation::load(&tx, id, snapshot_id)?;
            cycle.commit(
                &prepared,
                &format!("reply:{request_id}"),
                &completed.response.text,
                completed.response.provider_thread_id.as_deref(),
                completed.repaired,
            )?;
            conversation::write(&tx, &cycle)?;
            tx.commit()?;
            Ok(())
        })
    });
    execution::finish(&executor, &completed, result.is_ok()).await;
    result?;
    load(app, id)
}
