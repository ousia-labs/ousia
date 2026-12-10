use anyhow::{anyhow, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use tauri::AppHandle;
use uuid::Uuid;

use crate::analysis;
use crate::analysis::change::PerspectiveChanges;
use crate::analysis::feedback_style;
use crate::analysis::types::{
    AnalysisConversationContext, AnalysisConversationMessage, AnalysisConversationMessageOrigin,
    AnalysisConversationState, AnalysisLayer, AnalysisPerspective, FeedbackItem,
};
use crate::conversation as document_conversation;
use crate::document::types::ParagraphReference;
use crate::guided_revision::{self, edits};
use crate::inference::{AppLanguage, Cancellation, InferenceProvenance, InferenceService};
use crate::storage::db;
use crate::storage::paths;
use ousia_app_core::{
    conversation::{context as turn_context, Focus},
    guided::execution,
};

mod references;
#[cfg(test)]
mod tests;

pub(crate) struct PerspectiveEpochInput<'a> {
    pub document_id: &'a str,
    pub snapshot_id: &'a str,
    pub draft_hash: &'a str,
    pub provenance: &'a InferenceProvenance,
    pub language: AppLanguage,
    pub created_at: &'a str,
    pub source_text: &'a str,
    pub feedback_items: &'a [FeedbackItem],
    pub perspective_changes: &'a PerspectiveChanges,
}

struct TurnProposal {
    before: guided_revision::GuidedDocument,
    after: guided_revision::GuidedDocument,
    edits: Vec<edits::ParagraphEdit>,
    moves: Vec<edits::ParagraphMove>,
}

struct SuccessfulTurn<'a> {
    expected: AnalysisConversationState,
    user_message_id: &'a str,
    assistant_message_id: &'a str,
    user_text: &'a str,
    assistant_text: &'a str,
    assistant_references: Vec<ParagraphReference>,
    provenance: InferenceProvenance,
    language: AppLanguage,
    prepared: &'a turn_context::PreparedTurn,
    completed: &'a execution::CompletedTurn,
    proposal: Option<TurnProposal>,
}

pub fn load(
    app: &AppHandle,
    document_id: &str,
    snapshot_id: &str,
    context: AnalysisConversationContext,
) -> Result<AnalysisConversationState> {
    let stored = analysis::load_selected_snapshot_for_conversation(app, document_id, snapshot_id)?;
    let context = analysis::resolve_conversation_context(&stored, context)?;
    let opening_message = feedback_opening_message(&stored, &context)?;

    let conn = db::open_db(app)?;
    load_or_create_with_connection(&conn, document_id, snapshot_id, context, opening_message)
}

pub fn mark_message_revealed(
    app: &AppHandle,
    conversation_id: &str,
    message_id: &str,
) -> Result<()> {
    let conn = db::open_db(app)?;
    mark_message_revealed_with_connection(&conn, conversation_id, message_id)
}

pub async fn continue_turn(
    app: &AppHandle,
    inference: &InferenceService,
    document_id: &str,
    snapshot_id: &str,
    context: AnalysisConversationContext,
    request_id: &str,
    message: &str,
    cancellation: &Cancellation,
) -> Result<AnalysisConversationState> {
    ousia_app_core::guided::context::validate_input(request_id, message)?;
    let _lease = ousia_app_core::conversation::TurnLease::acquire(document_id)?;
    let stored = analysis::load_selected_snapshot_for_conversation(app, document_id, snapshot_id)?;
    let context = analysis::resolve_conversation_context(&stored, context)?;
    let checkpoint = analysis::conversation_checkpoint(&stored);
    let conn = db::open_db(app)?;
    let state = load_or_create_with_connection(
        &conn,
        document_id,
        snapshot_id,
        context.clone(),
        feedback_opening_message(&stored, &context)?,
    )?;
    let assistant_message_id = format!("reply:{request_id}");
    if state.messages.iter().any(|m| m.id == assistant_message_id) {
        return Ok(state);
    }
    let cycle = document_conversation::load(&conn, document_id, snapshot_id)?;
    let outcomes = guided_revision::proposal_outcomes(&conn, document_id, snapshot_id)?;
    drop(conn);
    let current_document = guided_revision::read_document(app, document_id)?;
    let executor = inference
        .executor()
        .await?
        .with_cancellation(cancellation.clone());
    let prepared = turn_context::prepare(
        turn_context::TurnContext {
            cycle: &cycle,
            document: &current_document,
            checkpoint: &checkpoint,
            focus: Focus {
                id: state.id.clone(),
                kind: context.kind().into(),
                key: context.key().into(),
            },
            proposal_outcomes: outcomes,
            language: executor.language(),
        },
        request_id,
        message,
    )?;
    let completed = execution::generate(&executor, &prepared, cancellation).await?;
    let reply = &completed.reply;
    let proposal = (!reply.edits.is_empty() || !reply.moves.is_empty()).then(|| TurnProposal {
        before: current_document.clone(),
        after: completed.after.clone(),
        edits: reply.edits.clone(),
        moves: reply.moves.clone(),
    });
    let next = executor.publish(|| {
        persist_successful_turn(
            app,
            SuccessfulTurn {
                expected: state,
                user_message_id: request_id,
                assistant_message_id: &assistant_message_id,
                user_text: &prepared.user_text,
                assistant_text: &reply.message,
                assistant_references: completed.references.clone(),
                provenance: completed.provenance.clone(),
                language: prepared.language,
                prepared: &prepared,
                completed: &completed,
                proposal,
            },
        )
    });
    execution::finish(&executor, &completed, next.is_ok()).await;
    next
}

fn load_or_create_with_connection(
    conn: &Connection,
    document_id: &str,
    snapshot_id: &str,
    context: AnalysisConversationContext,
    opening_message: Option<AnalysisConversationMessage>,
) -> Result<AnalysisConversationState> {
    if let Some(state) = load_with_connection(conn, document_id, &context)? {
        validate_identity(&state, document_id, snapshot_id, &context)?;
        return Ok(state);
    }

    let now = paths::now_iso();
    let state = AnalysisConversationState {
        id: format!("AC{}", Uuid::new_v4().simple()),
        document_id: document_id.to_string(),
        snapshot_id: snapshot_id.to_string(),
        context: context.clone(),
        messages: opening_message.into_iter().collect(),
        revealed_message_ids: Vec::new(),
        created_at: now.clone(),
        updated_at: now,
    };
    conn.execute(
        r#"
        INSERT OR IGNORE INTO analysis_conversations (
          id, document_id, snapshot_id, context_kind, context_key, state_json,
          created_at, updated_at
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
        "#,
        params![
            &state.id,
            document_id,
            snapshot_id,
            context.kind(),
            context.key(),
            persisted_state_json(&state)?,
            &state.created_at,
            &state.updated_at,
        ],
    )?;

    let persisted = load_with_connection(conn, document_id, &context)?
        .ok_or_else(|| anyhow!("Analysis conversation could not be created."))?;
    validate_identity(&persisted, document_id, snapshot_id, &context)?;
    Ok(persisted)
}

pub(crate) fn append_perspective_epochs_with_connection(
    conn: &Connection,
    input: PerspectiveEpochInput<'_>,
) -> Result<()> {
    let PerspectiveEpochInput {
        document_id,
        snapshot_id,
        draft_hash,
        provenance,
        language,
        created_at,
        source_text,
        feedback_items,
        perspective_changes,
    } = input;
    for perspective in AnalysisPerspective::all() {
        let matching = feedback_items
            .iter()
            .filter(|item| item.perspective() == Some(perspective))
            .collect::<Vec<_>>();
        if matching.len() != 1 {
            return Err(anyhow!(
                "Analysis snapshot must contain exactly one {perspective} perspective."
            ));
        }
        let item = matching[0];
        let context = AnalysisConversationContext::Perspective { perspective };
        if let Some(mut state) = load_with_connection(conn, document_id, &context)? {
            if state.document_id != document_id || state.context != context {
                return Err(anyhow!(
                    "Stored perspective conversation identity is invalid."
                ));
            }
            let current_json: String = conn.query_row(
                "SELECT state_json FROM analysis_conversations WHERE id = ?",
                [&state.id],
                |row| row.get(0),
            )?;
            let origin = if perspective_changes.is_changed(perspective) {
                AnalysisConversationMessageOrigin::AnalysisUpdate
            } else {
                AnalysisConversationMessageOrigin::AnalysisUnchanged
            };
            state.snapshot_id = snapshot_id.to_string();
            state.messages.push(epoch_message(
                item,
                source_text,
                snapshot_id,
                draft_hash,
                created_at,
                provenance,
                language,
                origin,
            )?);
            state.updated_at = created_at.to_string();
            let updated = conn.execute(
                r#"
                UPDATE analysis_conversations
                SET snapshot_id = ?, state_json = ?, updated_at = ?
                WHERE id = ? AND state_json = ?
                "#,
                params![
                    snapshot_id,
                    persisted_state_json(&state)?,
                    created_at,
                    &state.id,
                    current_json,
                ],
            )?;
            if updated != 1 {
                return Err(anyhow!(
                    "This perspective conversation changed while analysis was being saved."
                ));
            }
        } else {
            load_or_create_with_connection(
                conn,
                document_id,
                snapshot_id,
                context,
                Some(epoch_message(
                    item,
                    source_text,
                    snapshot_id,
                    draft_hash,
                    created_at,
                    provenance,
                    language,
                    AnalysisConversationMessageOrigin::AnalysisFeedback,
                )?),
            )?;
        }
    }
    Ok(())
}

fn epoch_message(
    item: &FeedbackItem,
    source_text: &str,
    snapshot_id: &str,
    draft_hash: &str,
    created_at: &str,
    provenance: &InferenceProvenance,
    language: AppLanguage,
    origin: AnalysisConversationMessageOrigin,
) -> Result<AnalysisConversationMessage> {
    let content = match origin {
        AnalysisConversationMessageOrigin::AnalysisUnchanged => references::OpeningContent {
            text: feedback_style::unchanged_perspective_message(language).to_string(),
            references: Vec::new(),
        },
        _ => references::opening_content(item, source_text, draft_hash)?,
    };
    Ok(AnalysisConversationMessage {
        id: new_message_id(),
        role: "assistant".to_string(),
        origin,
        text: content.text,
        references: content.references,
        source_excerpt: feedback_source_excerpt(item),
        timestamp: created_at.to_string(),
        snapshot_id: snapshot_id.to_string(),
        draft_hash: Some(draft_hash.to_string()),
        provenance: Some(provenance.clone()),
        language: Some(language),
    })
}

fn feedback_opening_message(
    stored: &analysis::StoredAnalysisSnapshot,
    context: &AnalysisConversationContext,
) -> Result<Option<AnalysisConversationMessage>> {
    let item = match context {
        AnalysisConversationContext::Perspective { perspective } => stored
            .snapshot
            .feedback_items
            .iter()
            .find(|item| item.perspective() == Some(*perspective)),
        AnalysisConversationContext::Feedback { feedback_id } => stored
            .snapshot
            .feedback_items
            .iter()
            .find(|item| item.id == *feedback_id),
    };
    let item =
        item.ok_or_else(|| anyhow!("This feedback item does not belong to the analysis."))?;

    let content = references::opening_content(
        item,
        &stored.snapshot.source_text,
        &stored.snapshot.draft_hash,
    )?;
    Ok(Some(AnalysisConversationMessage {
        id: new_message_id(),
        role: "assistant".to_string(),
        origin: AnalysisConversationMessageOrigin::AnalysisFeedback,
        text: content.text,
        references: content.references,
        source_excerpt: feedback_source_excerpt(item),
        timestamp: item.created_at.clone(),
        snapshot_id: stored.snapshot.id.clone(),
        draft_hash: Some(stored.snapshot.draft_hash.clone()),
        provenance: Some(stored.snapshot.provenance.clone()),
        language: Some(stored.snapshot.language),
    }))
}

#[cfg(test)]
fn feedback_opening_text(item: &FeedbackItem) -> String {
    item.finding.clone()
}

fn feedback_source_excerpt(item: &FeedbackItem) -> Option<String> {
    if item.layer != AnalysisLayer::Argument {
        return None;
    }
    item.anchor.as_ref().map(|anchor| anchor.quote.clone())
}

fn load_with_connection(
    conn: &Connection,
    document_id: &str,
    context: &AnalysisConversationContext,
) -> Result<Option<AnalysisConversationState>> {
    let state_json = conn
        .query_row(
            r#"
            SELECT state_json
            FROM analysis_conversations
            WHERE document_id = ? AND context_kind = ? AND context_key = ?
            "#,
            params![document_id, context.kind(), context.key()],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    let Some(state_json) = state_json else {
        return Ok(None);
    };
    let mut state = parse_persisted_state(&state_json)?;
    hydrate_revealed_messages(conn, &mut state)?;
    Ok(Some(state))
}

fn new_message_id() -> String {
    format!("AM{}", Uuid::new_v4().simple())
}

fn parse_persisted_state(value: &str) -> Result<AnalysisConversationState> {
    let mut state: AnalysisConversationState =
        serde_json::from_str(value).context("Stored analysis conversation is invalid.")?;
    state.revealed_message_ids.clear();
    Ok(state)
}

fn persisted_state_json(state: &AnalysisConversationState) -> Result<String> {
    let mut value = serde_json::to_value(state)?;
    if let Some(object) = value.as_object_mut() {
        object.remove("revealedMessageIds");
    }
    Ok(serde_json::to_string(&value)?)
}

fn hydrate_revealed_messages(
    conn: &Connection,
    state: &mut AnalysisConversationState,
) -> Result<()> {
    let mut statement = conn.prepare(
        r#"
        SELECT message_id
        FROM analysis_conversation_message_reveals
        WHERE conversation_id = ?
        ORDER BY revealed_at, message_id
        "#,
    )?;
    state.revealed_message_ids = statement
        .query_map([&state.id], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(())
}

fn validate_identity(
    state: &AnalysisConversationState,
    document_id: &str,
    snapshot_id: &str,
    context: &AnalysisConversationContext,
) -> Result<()> {
    if state.document_id != document_id
        || state.snapshot_id != snapshot_id
        || state.context != *context
    {
        return Err(anyhow!("Stored analysis conversation identity is invalid."));
    }
    Ok(())
}

fn mark_message_revealed_with_connection(
    conn: &Connection,
    conversation_id: &str,
    message_id: &str,
) -> Result<()> {
    let state_json = conn
        .query_row(
            "SELECT state_json FROM analysis_conversations WHERE id = ?",
            [conversation_id],
            |row| row.get::<_, String>(0),
        )
        .optional()?
        .ok_or_else(|| anyhow!("This analysis conversation does not exist."))?;
    let state = parse_persisted_state(&state_json)?;
    let message = state
        .messages
        .iter()
        .find(|message| message.id == message_id)
        .ok_or_else(|| anyhow!("This message does not belong to the analysis conversation."))?;
    if message.role != "assistant" {
        return Err(anyhow!("Only assistant messages have reveal state."));
    }

    conn.execute(
        r#"
        INSERT OR IGNORE INTO analysis_conversation_message_reveals (
          conversation_id, message_id, revealed_at
        ) VALUES (?, ?, ?)
        "#,
        params![conversation_id, message_id, paths::now_iso()],
    )?;
    Ok(())
}

fn persist_successful_turn(
    app: &AppHandle,
    turn: SuccessfulTurn<'_>,
) -> Result<AnalysisConversationState> {
    let SuccessfulTurn {
        expected,
        user_message_id,
        assistant_message_id,
        user_text,
        assistant_text,
        assistant_references,
        provenance,
        language,
        prepared,
        completed,
        proposal,
    } = turn;
    let document_id = expected.document_id.clone();
    crate::document::with_lock(&document_id, || {
        guided_revision::recover(app, &document_id)?;
        let current_document = guided_revision::read_document(app, &document_id)?;
        let mut conn = db::open_db(app)?;
        let transaction = conn.transaction()?;
        let selected_snapshot_id = transaction
            .query_row(
                "SELECT current_analysis_snapshot_id FROM documents WHERE id = ?",
                [&expected.document_id],
                |row| row.get::<_, Option<String>>(0),
            )?
            .ok_or_else(|| anyhow!("The document no longer has a selected analysis."))?;
        if selected_snapshot_id != expected.snapshot_id {
            return Err(anyhow!(
                "The selected analysis changed while the reply was being generated."
            ));
        }

        let current_json: String = transaction.query_row(
            "SELECT state_json FROM analysis_conversations WHERE id = ?",
            [&expected.id],
            |row| row.get(0),
        )?;
        let current = parse_persisted_state(&current_json)?;
        if serde_json::to_value(&current.messages)? != serde_json::to_value(&expected.messages)? {
            return Err(anyhow!(
                "This analysis conversation changed while the reply was being generated."
            ));
        }

        let user_timestamp = paths::now_iso();
        let assistant_timestamp = paths::now_iso();
        let mut next = current;
        next.messages.push(AnalysisConversationMessage {
            id: user_message_id.to_string(),
            role: "user".to_string(),
            origin: AnalysisConversationMessageOrigin::ConversationTurn,
            text: user_text.to_string(),
            references: Vec::new(),
            source_excerpt: None,
            timestamp: user_timestamp,
            snapshot_id: next.snapshot_id.clone(),
            draft_hash: None,
            provenance: None,
            language: None,
        });
        next.messages.push(AnalysisConversationMessage {
            id: assistant_message_id.to_string(),
            role: "assistant".to_string(),
            origin: AnalysisConversationMessageOrigin::ConversationTurn,
            text: assistant_text.to_string(),
            references: assistant_references,
            source_excerpt: None,
            timestamp: assistant_timestamp,
            snapshot_id: next.snapshot_id.clone(),
            draft_hash: None,
            provenance: Some(provenance),
            language: Some(language),
        });
        next.updated_at = paths::now_iso();
        let next_json = persisted_state_json(&next)?;
        let updated = transaction.execute(
            r#"
        UPDATE analysis_conversations
        SET state_json = ?, updated_at = ?
        WHERE id = ? AND state_json = ?
        "#,
            params![&next_json, &next.updated_at, &next.id, &current_json],
        )?;
        if updated != 1 {
            return Err(anyhow!(
                "This analysis conversation changed while the reply was being generated."
            ));
        }
        if let Some(proposal) = proposal {
            guided_revision::append_external_proposal(
                &transaction,
                guided_revision::ExternalProposal {
                    document_id: &expected.document_id,
                    snapshot_id: &next.snapshot_id,
                    message_id: assistant_message_id,
                    before: proposal.before,
                    current_revision: &current_document.revision,
                    after: proposal.after,
                    edits: proposal.edits,
                    moves: proposal.moves,
                },
            )?;
        }
        let mut cycle = document_conversation::load(&transaction, &document_id, &next.snapshot_id)?;
        cycle.commit(
            prepared,
            assistant_message_id,
            &completed.response.text,
            completed.response.provider_thread_id.as_deref(),
            completed.repaired,
        )?;
        document_conversation::write(&transaction, &cycle)?;
        transaction.commit()?;
        hydrate_revealed_messages(&conn, &mut next)?;
        Ok(next)
    })
}
