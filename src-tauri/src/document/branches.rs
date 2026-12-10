use std::{collections::HashMap, fs};

use anyhow::{anyhow, bail, ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use tauri::AppHandle;
use uuid::Uuid;

use crate::analysis::types::{AnalysisConversationContext, AnalysisConversationState};
use crate::document;
use crate::guided_revision::GuidedConversation;
use crate::inference::WorkingMode;
use crate::storage::{db, paths};

use super::types::{BranchCreationResult, DocumentBranchListItem, DocumentListItem};

const MAX_BRANCH_LABEL_LENGTH: usize = 80;

fn validated_label(label: &str) -> Result<String> {
    let label = label.trim();
    if label.is_empty() {
        bail!("Branch name cannot be empty.");
    }
    if label.chars().count() > MAX_BRANCH_LABEL_LENGTH {
        bail!("Branch name must contain at most 80 characters.");
    }
    Ok(label.to_string())
}

pub fn list(app: &AppHandle) -> Result<Vec<DocumentListItem>> {
    let conn = db::open_db(app)?;
    list_from_connection(&conn)
}

pub(super) fn list_from_connection(conn: &Connection) -> Result<Vec<DocumentListItem>> {
    let mut statement = conn.prepare(
        "SELECT id, title, draft_number, active_document_id
         FROM ideas ORDER BY sidebar_position ASC, id ASC",
    )?;
    let ideas = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut branch_statement = conn.prepare(
        "SELECT branch.document_id, branch.parent_document_id,
                branch.branch_number, branch.label, branch.working_mode
         FROM document_branches AS branch
         WHERE branch.idea_id = ? ORDER BY branch.parent_document_id IS NOT NULL, branch.sidebar_position ASC, branch.document_id ASC",
    )?;
    ideas
        .into_iter()
        .map(|(id, title, draft_number, active_branch_id)| {
            let branches = branch_statement
                .query_map([&id], |row| {
                    let value: String = row.get(4)?;
                    let working_mode = parse_mode(&value).map_err(|error| {
                        rusqlite::Error::FromSqlConversionFailure(
                            4,
                            rusqlite::types::Type::Text,
                            error.into(),
                        )
                    })?;
                    Ok(DocumentBranchListItem {
                        id: row.get(0)?,
                        parent_id: row.get(1)?,
                        branch_number: row.get(2)?,
                        label: row.get(3)?,
                        title: title.clone(),
                        working_mode,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(DocumentListItem {
                id,
                title,
                draft_number,
                active_branch_id,
                branches,
            })
        })
        .collect()
}

pub fn register_root(
    transaction: &Transaction<'_>,
    document_id: &str,
    title: &str,
    draft_number: i64,
    now: &str,
) -> Result<()> {
    transaction.execute(
        "INSERT INTO ideas(id, title, draft_number, active_document_id, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?)",
        params![document_id, title, draft_number, document_id, now, now],
    )?;
    transaction.execute(
        "INSERT INTO document_branches(
           document_id, idea_id, parent_document_id, branch_number, working_mode, created_at
         ) VALUES (?, ?, NULL, 0, 'feedback', ?)",
        params![document_id, document_id, now],
    )?;
    super::ordering::prepend_idea(transaction, document_id)?;
    Ok(())
}

pub fn select(app: &AppHandle, document_id: &str) -> Result<()> {
    super::branch_management::with_tree_lock(|| {
        let conn = db::open_db(app)?;
        let updated = conn.execute(
            "UPDATE ideas SET active_document_id = ?, updated_at = ?
         WHERE id = (SELECT idea_id FROM document_branches WHERE document_id = ?)",
            params![document_id, paths::now_iso(), document_id],
        )?;
        if updated != 1 {
            bail!("Unknown idea branch.");
        }
        Ok(())
    })
}

pub fn set_working_mode(
    app: &AppHandle,
    document_id: &str,
    mode: WorkingMode,
) -> Result<WorkingMode> {
    let conn = db::open_db(app)?;
    let updated = conn.execute(
        "UPDATE document_branches SET working_mode = ? WHERE document_id = ?",
        params![mode_name(mode), document_id],
    )?;
    if updated != 1 {
        bail!("Unknown idea branch.");
    }
    Ok(mode)
}

pub fn rename_label(app: &AppHandle, document_id: &str, label: &str) -> Result<String> {
    let mut conn = db::open_db(app)?;
    let transaction = conn.transaction()?;
    let label = rename_label_with_connection(&transaction, document_id, label)?;
    transaction.commit()?;
    Ok(label)
}

fn rename_label_with_connection(
    conn: &Connection,
    document_id: &str,
    label: &str,
) -> Result<String> {
    let label = validated_label(label)?;
    let updated = conn.execute(
        "UPDATE document_branches SET label = ?
         WHERE document_id = ? AND parent_document_id IS NOT NULL",
        params![&label, document_id],
    )?;
    if updated != 1 {
        bail!("Only child branches can be renamed.");
    }
    conn.execute(
        "UPDATE ideas SET updated_at = ?
         WHERE id = (SELECT idea_id FROM document_branches WHERE document_id = ?)",
        params![paths::now_iso(), document_id],
    )?;
    Ok(label)
}

pub(crate) fn set_shared_title(
    conn: &Connection,
    document_id: &str,
    title: &str,
    updated_at: &str,
) -> Result<()> {
    let idea_id = conn
        .query_row(
            "SELECT idea_id FROM document_branches WHERE document_id = ?",
            [document_id],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    let Some(idea_id) = idea_id else {
        conn.execute(
            "UPDATE documents SET title = ?, updated_at = ? WHERE id = ?",
            params![title, updated_at, document_id],
        )?;
        return Ok(());
    };

    conn.execute(
        "UPDATE ideas SET title = ?, updated_at = ? WHERE id = ?",
        params![title, updated_at, &idea_id],
    )?;
    conn.execute(
        "UPDATE documents SET title = ?, updated_at = ?
         WHERE id IN (SELECT document_id FROM document_branches WHERE idea_id = ?)",
        params![title, updated_at, &idea_id],
    )?;
    Ok(())
}

fn creation_source(conn: &Connection, document_id: &str) -> Result<(String, String)> {
    let (idea_id, title, parent_id): (String, String, Option<String>) = conn
        .query_row(
            "SELECT branch.idea_id, idea.title, branch.parent_document_id
             FROM document_branches AS branch
             JOIN ideas AS idea ON idea.id = branch.idea_id
             WHERE branch.document_id = ?",
            [document_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?
        .context("Unknown idea branch.")?;
    ensure!(
        parent_id.is_none(),
        "Branches can only be created from the main idea."
    );
    Ok((idea_id, title))
}

pub fn create(
    app: &AppHandle,
    source_document_id: &str,
    label: &str,
) -> Result<BranchCreationResult> {
    let label = validated_label(label)?;
    super::branch_management::with_tree_lock(|| {
        document::with_lock(source_document_id, || {
            let mut conn = db::open_db(app)?;
            creation_source(&conn, source_document_id)?;
            crate::guided_revision::recover(app, source_document_id)?;
            let content = fs::read_to_string(paths::draft_path(app, source_document_id)?)?;
            let (idea_id, source_title) = creation_source(&conn, source_document_id)?;
            let branch_number: i64 = conn.query_row(
                "SELECT COALESCE(MAX(branch_number), 0) + 1
             FROM document_branches WHERE idea_id = ? AND parent_document_id = ?",
                params![&idea_id, source_document_id],
                |row| row.get(0),
            )?;
            let branch_id = Uuid::new_v4().to_string();
            let now = paths::now_iso();
            let directory = paths::document_dir(app, &branch_id)?;
            fs::write(paths::draft_path(app, &branch_id)?, &content)?;

            let result = (|| -> Result<()> {
                let tx = conn.transaction()?;
                tx.execute(
                    "INSERT INTO documents(
                   id, title, source_kind, draft_number, current_assessment_run_id,
                   current_analysis_snapshot_id, created_at, updated_at
                 ) VALUES (?, ?, 'draft', NULL, NULL, NULL, ?, ?)",
                    params![&branch_id, &source_title, &now, &now],
                )?;
                tx.execute(
                    "INSERT INTO document_branches(
                   document_id, idea_id, parent_document_id, branch_number,
                   label, working_mode, created_at
                 ) SELECT ?, idea_id, document_id, ?, ?, working_mode, ?
                   FROM document_branches WHERE document_id = ?",
                    params![&branch_id, branch_number, &label, &now, source_document_id],
                )?;
                super::ordering::append_branch(&tx, &branch_id)?;
                super::article::clone_source(&tx, source_document_id, &branch_id)?;
                let (source_snapshot, target_snapshot, feedback_map) =
                    clone_selected_analysis(&tx, source_document_id, &branch_id)?;
                clone_conversations(
                    &tx,
                    source_document_id,
                    &branch_id,
                    source_snapshot.as_deref(),
                    target_snapshot.as_deref(),
                    &feedback_map,
                )?;
                tx.execute(
                    "UPDATE ideas SET active_document_id = ?, updated_at = ? WHERE id = ?",
                    params![&branch_id, &now, &idea_id],
                )?;
                tx.commit()?;
                Ok(())
            })();
            if let Err(error) = result {
                let _ = fs::remove_dir_all(&directory);
                return Err(error);
            }
            Ok(BranchCreationResult { idea_id, branch_id })
        })
    })
}

type AnalysisClone = (Option<String>, Option<String>, HashMap<String, String>);

fn clone_selected_analysis(
    tx: &Transaction<'_>,
    source_document_id: &str,
    branch_id: &str,
) -> Result<AnalysisClone> {
    let pointers: (Option<String>, Option<String>) = tx.query_row(
        "SELECT current_assessment_run_id, current_analysis_snapshot_id
         FROM documents WHERE id = ?",
        [source_document_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let mut assessment_map = HashMap::new();
    if let Some(source_assessment) = pointers.0.as_deref() {
        let next = clone_assessment(tx, source_assessment, branch_id)?;
        assessment_map.insert(source_assessment.to_string(), next.clone());
        tx.execute(
            "UPDATE documents SET current_assessment_run_id = ? WHERE id = ?",
            params![next, branch_id],
        )?;
    }
    let mut feedback_map = HashMap::new();
    let target_snapshot = if let Some(source_snapshot) = pointers.1.as_deref() {
        let source_assessment: String = tx.query_row(
            "SELECT assessment_run_id FROM analysis_snapshots WHERE id = ?",
            [source_snapshot],
            |row| row.get(0),
        )?;
        let assessment = if let Some(id) = assessment_map.get(&source_assessment) {
            id.clone()
        } else {
            let id = clone_assessment(tx, &source_assessment, branch_id)?;
            assessment_map.insert(source_assessment, id.clone());
            id
        };
        if pointers.0.is_none() {
            tx.execute(
                "UPDATE documents SET current_assessment_run_id = ? WHERE id = ?",
                params![&assessment, branch_id],
            )?;
        }
        let (snapshot, map) = clone_snapshot(tx, source_snapshot, branch_id, &assessment)?;
        feedback_map = map;
        tx.execute(
            "UPDATE documents SET current_analysis_snapshot_id = ? WHERE id = ?",
            params![&snapshot, branch_id],
        )?;
        Some(snapshot)
    } else {
        None
    };
    Ok((pointers.1, target_snapshot, feedback_map))
}

fn clone_assessment(tx: &Transaction<'_>, source: &str, branch: &str) -> Result<String> {
    let id = Uuid::new_v4().to_string();
    let inserted = tx.execute(
        "INSERT INTO assessment_runs(
           id, document_id, draft_hash, draft_markdown, assessment_json, raw_response,
           inference_provider, inference_model, generation_language, created_at
         ) SELECT ?, ?, draft_hash, draft_markdown, assessment_json, raw_response,
                  inference_provider, inference_model, generation_language, created_at
           FROM assessment_runs WHERE id = ?",
        params![&id, branch, source],
    )?;
    if inserted != 1 {
        bail!("The source assessment could not be copied.");
    }
    Ok(id)
}

fn clone_snapshot(
    tx: &Transaction<'_>,
    source: &str,
    branch: &str,
    assessment: &str,
) -> Result<(String, HashMap<String, String>)> {
    let id = Uuid::new_v4().to_string();
    let inserted = tx.execute(
        "INSERT INTO analysis_snapshots(
           id, document_id, draft_hash, source_text, assessment_run_id,
           document_analysis_json, internal_analysis_json, inference_provider,
           inference_model, generation_language, created_at
         ) SELECT ?, ?, draft_hash, source_text, ?, document_analysis_json,
                  internal_analysis_json, inference_provider, inference_model,
                  generation_language, created_at
           FROM analysis_snapshots WHERE id = ?",
        params![&id, branch, assessment, source],
    )?;
    if inserted != 1 {
        bail!("The source analysis could not be copied.");
    }
    let source_ids = {
        let mut statement =
            tx.prepare("SELECT id FROM feedback_items WHERE snapshot_id = ? ORDER BY rank")?;
        let rows = statement
            .query_map([source], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows
    };
    let mut map = HashMap::new();
    for source_feedback_id in source_ids {
        let feedback_id = Uuid::new_v4().to_string();
        tx.execute(
            "INSERT INTO feedback_items(
               id, snapshot_id, scope, layer, document_kind, argument_kind,
               expression_kind, cause, finding, explanation, question, risk,
               verification_mode, rank, status, anchor_json, dependency_json,
               argument_weight, created_at, updated_at
             ) SELECT ?, ?, scope, layer, document_kind, argument_kind,
                      expression_kind, cause, finding, explanation, question, risk,
                      verification_mode, rank, status, anchor_json, dependency_json,
                      argument_weight, created_at, updated_at
               FROM feedback_items WHERE id = ?",
            params![&feedback_id, &id, &source_feedback_id],
        )?;
        map.insert(source_feedback_id, feedback_id);
    }
    Ok((id, map))
}

fn clone_conversations(
    tx: &Transaction<'_>,
    source_document_id: &str,
    branch_id: &str,
    source_snapshot: Option<&str>,
    target_snapshot: Option<&str>,
    feedback_map: &HashMap<String, String>,
) -> Result<()> {
    let (Some(source_snapshot), Some(target_snapshot)) = (source_snapshot, target_snapshot) else {
        return Ok(());
    };
    let mut cloned_message_ids = HashMap::new();
    let mut cloned_focuses = HashMap::new();
    let rows = {
        let mut statement = tx.prepare(
            "SELECT id, context_kind, context_key, state_json, created_at, updated_at
             FROM analysis_conversations WHERE document_id = ? AND snapshot_id = ?",
        )?;
        let rows = statement
            .query_map(params![source_document_id, source_snapshot], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows
    };
    for (source_id, kind, key, json, created, updated) in rows {
        let mut state: AnalysisConversationState = serde_json::from_str(&json)?;
        let id = Uuid::new_v4().to_string();
        state.id = id.clone();
        state.document_id = branch_id.to_string();
        state.snapshot_id = target_snapshot.to_string();
        state
            .messages
            .retain(|message| message.snapshot_id == source_snapshot);
        let mut message_map = HashMap::new();
        for message in &mut state.messages {
            let source_message_id = message.id.clone();
            message.id = format!("AM{}", Uuid::new_v4().simple());
            message.snapshot_id = target_snapshot.to_string();
            message_map.insert(source_message_id, message.id.clone());
        }
        cloned_message_ids.extend(message_map.clone());
        let context_key = match state.context.clone() {
            AnalysisConversationContext::Feedback { feedback_id } => {
                let next = feedback_map.get(&feedback_id).cloned().ok_or_else(|| {
                    anyhow!("Branch feedback conversation is missing its finding.")
                })?;
                state.context = AnalysisConversationContext::Feedback {
                    feedback_id: next.clone(),
                };
                next
            }
            _ => key,
        };
        cloned_focuses.insert(
            source_id.clone(),
            ousia_app_core::conversation::Focus {
                id: id.clone(),
                kind: kind.clone(),
                key: context_key.clone(),
            },
        );
        tx.execute(
            "INSERT INTO analysis_conversations(
               id, document_id, snapshot_id, context_kind, context_key,
               state_json, created_at, updated_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                &id,
                branch_id,
                target_snapshot,
                kind,
                context_key,
                serde_json::to_string(&state)?,
                created,
                updated
            ],
        )?;
        for (source_message_id, target_message_id) in message_map {
            let revealed_at: Option<String> = tx
                .query_row(
                    "SELECT revealed_at FROM analysis_conversation_message_reveals
                     WHERE conversation_id = ? AND message_id = ?",
                    params![&source_id, source_message_id],
                    |row| row.get(0),
                )
                .optional()?;
            if let Some(revealed_at) = revealed_at {
                tx.execute(
                    "INSERT INTO analysis_conversation_message_reveals(
                       conversation_id, message_id, revealed_at
                     ) VALUES (?, ?, ?)",
                    params![&id, target_message_id, revealed_at],
                )?;
            }
        }
    }

    let guided_json: Option<String> = tx
        .query_row(
            "SELECT state_json FROM guided_sessions WHERE document_id = ?",
            [source_document_id],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(json) = guided_json {
        let mut state: GuidedConversation = serde_json::from_str(&json)?;
        if state.snapshot_id != source_snapshot {
            return crate::conversation::fork(
                tx,
                source_document_id,
                branch_id,
                target_snapshot,
                &cloned_focuses,
                &cloned_message_ids,
            );
        }
        let source_focus_id = state.id.clone();
        state.id = Uuid::new_v4().to_string();
        cloned_focuses.insert(
            source_focus_id,
            ousia_app_core::conversation::Focus::guided(&state.id),
        );
        state.document_id = branch_id.to_string();
        state.snapshot_id = target_snapshot.to_string();
        state
            .messages
            .retain(|message| message.snapshot_id == source_snapshot);
        let mut message_map = HashMap::new();
        for message in &mut state.messages {
            let source_message_id = message.id.clone();
            message.id = format!("GM{}", Uuid::new_v4().simple());
            message.snapshot_id = target_snapshot.to_string();
            message_map.insert(source_message_id, message.id.clone());
        }
        cloned_message_ids.extend(message_map);
        state
            .proposals
            .retain(|proposal| proposal.snapshot_id == source_snapshot);
        for proposal in &mut state.proposals {
            proposal.id = format!("GP{}", Uuid::new_v4().simple());
            proposal.snapshot_id = target_snapshot.to_string();
            proposal.message_id = cloned_message_ids
                .get(&proposal.message_id)
                .cloned()
                .ok_or_else(|| anyhow!("Branch proposal is missing its source message."))?;
        }
        state.revealed_message_ids = state
            .revealed_message_ids
            .iter()
            .filter_map(|id| cloned_message_ids.get(id).cloned())
            .collect();
        tx.execute(
            "INSERT INTO guided_sessions(document_id, state_json)
             VALUES (?, ?)",
            params![branch_id, serde_json::to_string(&state)?],
        )?;
    }
    crate::conversation::fork(
        tx,
        source_document_id,
        branch_id,
        target_snapshot,
        &cloned_focuses,
        &cloned_message_ids,
    )
}

pub fn idea_document_ids(app: &AppHandle, idea_id: &str) -> Result<Vec<String>> {
    let conn = db::open_db(app)?;
    let mut statement =
        conn.prepare("SELECT document_id FROM document_branches WHERE idea_id = ?")?;
    let ids = statement
        .query_map([idea_id], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(ids)
}

pub fn provider_threads(app: &AppHandle, document_ids: &[String]) -> Result<Vec<String>> {
    let conn = db::open_db(app)?;
    let mut threads = Vec::new();
    for id in document_ids {
        if let Some(binding) = crate::conversation::read(&conn, id)?.and_then(|cycle| cycle.binding)
        {
            threads.push(binding.thread_id);
        }
    }
    threads.sort();
    threads.dedup();
    Ok(threads)
}

pub fn delete_idea(app: &AppHandle, idea_id: &str) -> Result<()> {
    super::branch_management::with_tree_lock(|| delete_idea_unlocked(app, idea_id))
}

fn delete_idea_unlocked(app: &AppHandle, idea_id: &str) -> Result<()> {
    let ids = idea_document_ids(app, idea_id)?;
    let conn = db::open_db(app)?;
    let deleted = conn.execute("DELETE FROM ideas WHERE id = ?", [idea_id])?;
    if deleted != 1 {
        bail!("Unknown idea.");
    }
    for id in ids {
        conn.execute("DELETE FROM documents WHERE id = ?", [&id])?;
        let directory = paths::documents_dir(app)?.join(id);
        if directory.exists() {
            fs::remove_dir_all(directory)?;
        }
    }
    Ok(())
}

fn mode_name(mode: WorkingMode) -> &'static str {
    match mode {
        WorkingMode::Feedback => "feedback",
        WorkingMode::Guided => "guided",
    }
}

fn parse_mode(value: &str) -> Result<WorkingMode> {
    match value {
        "feedback" => Ok(WorkingMode::Feedback),
        "guided" => Ok(WorkingMode::Guided),
        _ => Err(anyhow!("Unknown working mode.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::types::{AnalysisConversationMessage, AnalysisConversationMessageOrigin};
    use crate::guided_revision::{
        edits::ParagraphEdit, GuidedDocument, GuidedMessage, Proposal, ProposalStatus,
    };
    use rusqlite::Connection;

    fn message(id: &str, snapshot_id: &str, text: &str) -> AnalysisConversationMessage {
        AnalysisConversationMessage {
            id: id.to_string(),
            role: "user".to_string(),
            origin: AnalysisConversationMessageOrigin::ConversationTurn,
            text: text.to_string(),
            references: Vec::new(),
            source_excerpt: None,
            timestamp: id.to_string(),
            snapshot_id: snapshot_id.to_string(),
            draft_hash: None,
            provenance: None,
            language: None,
        }
    }

    #[test]
    fn cloned_branch_state_uses_fresh_ids_and_no_provider_binding() -> Result<()> {
        let mut conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        db::init_schema(&conn)?;
        conn.execute_batch(
            r#"
            INSERT INTO documents(
              id, title, source_kind, draft_number, current_assessment_run_id,
              current_analysis_snapshot_id, created_at, updated_at
            ) VALUES
              ('source', 'Idea', 'draft', 1, 'assessment', 'snapshot', 'now', 'now'),
              ('target', 'Idea', 'draft', NULL, NULL, NULL, 'now', 'now');
            INSERT INTO ideas(
              id, title, draft_number, active_document_id, created_at, updated_at
            ) VALUES ('source', 'Idea', 1, 'source', 'now', 'now');
            INSERT INTO document_branches(
              document_id, idea_id, parent_document_id, branch_number,
              working_mode, created_at
            ) VALUES
              ('source', 'source', NULL, 0, 'guided', 'now'),
              ('target', 'source', 'source', 1, 'guided', 'now');
            INSERT INTO assessment_runs(
              id, document_id, draft_hash, draft_markdown, assessment_json,
              raw_response, inference_provider, inference_model,
              generation_language, created_at
            ) VALUES (
              'assessment', 'source', 'hash', 'Current text', '{}', '{}',
              'open_ai', 'model', 'en', 'now'
            );
            INSERT INTO analysis_snapshots(
              id, document_id, draft_hash, source_text, assessment_run_id,
              document_analysis_json, internal_analysis_json, inference_provider,
              inference_model, generation_language, created_at
            ) VALUES (
              'snapshot', 'source', 'hash', 'Current text', 'assessment', '{}', '{}',
              'open_ai', 'model', 'en', 'now'
            );
            INSERT INTO feedback_items(
              id, snapshot_id, scope, layer, finding, explanation, rank, status,
              dependency_json, argument_weight, created_at, updated_at
            ) VALUES (
              'feedback', 'snapshot', 'text', 'argument', 'Finding', 'Reason', 1,
              'active', '{}', 1, 'now', 'now'
            );
            "#,
        )?;
        let analysis = AnalysisConversationState {
            id: "analysis-conversation".to_string(),
            document_id: "source".to_string(),
            snapshot_id: "snapshot".to_string(),
            context: AnalysisConversationContext::Feedback {
                feedback_id: "feedback".to_string(),
            },
            messages: vec![
                message("old-analysis-message", "old-snapshot", "old"),
                message("analysis-message", "snapshot", "current"),
            ],
            revealed_message_ids: vec!["analysis-message".to_string()],
            created_at: "now".to_string(),
            updated_at: "now".to_string(),
        };
        conn.execute(
            "INSERT INTO analysis_conversations(
               id, document_id, snapshot_id, context_kind, context_key,
               state_json, created_at, updated_at
             ) VALUES (?, 'source', 'snapshot', 'feedback', 'feedback', ?, 'now', 'now')",
            params![analysis.id, serde_json::to_string(&analysis)?],
        )?;
        conn.execute(
            "INSERT INTO analysis_conversation_message_reveals(
               conversation_id, message_id, revealed_at
             ) VALUES ('analysis-conversation', 'analysis-message', 'now')",
            [],
        )?;
        let guided = GuidedConversation {
            id: "guided-conversation".to_string(),
            document_id: "source".to_string(),
            snapshot_id: "snapshot".to_string(),
            messages: vec![
                GuidedMessage {
                    id: "old-guided-message".to_string(),
                    role: "user".to_string(),
                    text: "old".to_string(),
                    references: Vec::new(),
                    snapshot_id: "old-snapshot".to_string(),
                    origin: "conversation_turn".to_string(),
                    timestamp: "old".to_string(),
                    provenance: None,
                    language: None,
                },
                GuidedMessage {
                    id: "guided-message".to_string(),
                    role: "user".to_string(),
                    text: "current".to_string(),
                    references: Vec::new(),
                    snapshot_id: "snapshot".to_string(),
                    origin: "conversation_turn".to_string(),
                    timestamp: "now".to_string(),
                    provenance: None,
                    language: None,
                },
            ],
            proposals: vec![Proposal {
                id: "proposal".to_string(),
                message_id: "analysis-message".to_string(),
                snapshot_id: "snapshot".to_string(),
                before: GuidedDocument::new("Idea".to_string(), "Current text".to_string()),
                after: GuidedDocument::new("Idea".to_string(), "Revised text".to_string()),
                edits: vec![ParagraphEdit {
                    kind: "replace".to_string(),
                    paragraph_id: "p1".to_string(),
                    expected: "Current text".to_string(),
                    replacement: "Revised text".to_string(),
                }],
                moves: vec![],
                status: ProposalStatus::Pending,
            }],
            revealed_message_ids: vec!["guided-message".to_string()],
        };
        conn.execute(
            "INSERT INTO guided_sessions(document_id, state_json)
             VALUES ('source', ?)",
            [serde_json::to_string(&guided)?],
        )?;

        let source_cycle = ousia_app_core::conversation::Cycle {
            document_id:"source".into(), snapshot_id:"snapshot".into(),
            messages:vec![
                ousia_app_core::conversation::Message {id:"analysis-message".into(), role:"user".into(),
                    focus:ousia_app_core::conversation::Focus{id:analysis.id.clone(),kind:"feedback".into(),key:"feedback".into()},
                    content:serde_json::json!({"applicationContext":{"documentId":"source","snapshotId":"snapshot",
                        "focus":{"id":analysis.id,"kind":"feedback","key":"feedback"}},"userMessage":"Current question"}).to_string()},
                ousia_app_core::conversation::Message {id:"guided-message".into(),role:"user".into(),
                    focus:ousia_app_core::conversation::Focus::guided(&guided.id),
                    content:serde_json::json!({"applicationContext":{"documentId":"source","snapshotId":"snapshot",
                        "focus":{"id":guided.id,"kind":"guided","key":"guided"}},"userMessage":"Guided question"}).to_string()},
            ],
            binding:Some(ousia_app_core::conversation::ThreadBinding{snapshot_id:"snapshot".into(),
                thread_id:"source-thread".into(),last_message_id:"guided-message".into()}),
        };
        crate::conversation::write(&conn, &source_cycle)?;
        let tx = conn.transaction()?;
        let (source_snapshot, target_snapshot, feedback_map) =
            clone_selected_analysis(&tx, "source", "target")?;
        clone_conversations(
            &tx,
            "source",
            "target",
            source_snapshot.as_deref(),
            target_snapshot.as_deref(),
            &feedback_map,
        )?;
        tx.commit()?;

        let target_snapshot = target_snapshot.expect("target snapshot");
        assert_ne!(target_snapshot, "snapshot");
        assert_ne!(feedback_map["feedback"], "feedback");
        let analysis_json: String = conn.query_row(
            "SELECT state_json FROM analysis_conversations WHERE document_id = 'target'",
            [],
            |row| row.get(0),
        )?;
        let cloned_analysis: AnalysisConversationState = serde_json::from_str(&analysis_json)?;
        assert_eq!(cloned_analysis.document_id, "target");
        assert_eq!(cloned_analysis.snapshot_id, target_snapshot);
        assert_eq!(cloned_analysis.messages.len(), 1);
        assert_ne!(cloned_analysis.messages[0].id, "analysis-message");
        assert_eq!(
            cloned_analysis.context,
            AnalysisConversationContext::Feedback {
                feedback_id: feedback_map["feedback"].clone(),
            }
        );

        let cycle = crate::conversation::load(&conn, "target", &target_snapshot)?;
        assert!(cycle.binding.is_none());
        let guided_json: String = conn.query_row(
            "SELECT state_json FROM guided_sessions WHERE document_id = 'target'",
            [],
            |row| row.get(0),
        )?;
        let cloned_guided: GuidedConversation = serde_json::from_str(&guided_json)?;
        assert_eq!(cloned_guided.document_id, "target");
        assert_eq!(cloned_guided.messages.len(), 1);
        assert_ne!(cloned_guided.messages[0].id, "guided-message");
        assert_eq!(cloned_guided.proposals.len(), 1);
        assert_eq!(
            cloned_guided.proposals[0].message_id,
            cloned_analysis.messages[0].id
        );
        assert_eq!(cloned_guided.revealed_message_ids.len(), 1);
        assert_eq!(cycle.messages.len(), 2);
        assert_eq!(cycle.messages[0].id, cloned_analysis.messages[0].id);
        assert_eq!(cycle.messages[1].focus.id, cloned_guided.id);
        let envelope: serde_json::Value = serde_json::from_str(&cycle.messages[0].content)?;
        assert_eq!(envelope["applicationContext"]["documentId"], "target");
        assert_eq!(
            envelope["applicationContext"]["snapshotId"],
            target_snapshot
        );
        assert_eq!(
            envelope["applicationContext"]["focus"]["key"],
            feedback_map["feedback"]
        );
        assert_eq!(
            crate::conversation::load(&conn, "source", "snapshot")?,
            source_cycle
        );
        Ok(())
    }

    #[test]
    fn shared_title_and_branch_labels_have_separate_scope() -> Result<()> {
        let conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        db::init_schema(&conn)?;
        conn.execute_batch(
            r#"
            INSERT INTO documents(
              id, title, source_kind, draft_number, created_at, updated_at
            ) VALUES
              ('root', 'Old title', 'draft', 1, 'now', 'now'),
              ('child', 'Diverged title', 'draft', NULL, 'now', 'now');
            INSERT INTO ideas(
              id, title, draft_number, active_document_id, created_at, updated_at
            ) VALUES ('root', 'Old title', 1, 'child', 'now', 'now');
            INSERT INTO document_branches(
              document_id, idea_id, parent_document_id, branch_number,
              label, working_mode, created_at
            ) VALUES
              ('root', 'root', NULL, 0, NULL, 'feedback', 'now'),
              ('child', 'root', 'root', 1, 'Village launch', 'feedback', 'now');
            "#,
        )?;

        set_shared_title(&conn, "child", "Shared title", "later")?;
        let idea_title: String =
            conn.query_row("SELECT title FROM ideas WHERE id = 'root'", [], |row| {
                row.get(0)
            })?;
        let titles = conn
            .prepare("SELECT title FROM documents ORDER BY id")?
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        assert_eq!(idea_title, "Shared title");
        assert_eq!(titles, vec!["Shared title", "Shared title"]);

        assert_eq!(
            rename_label_with_connection(&conn, "child", "  City launch  ")?,
            "City launch"
        );
        let label: String = conn.query_row(
            "SELECT label FROM document_branches WHERE document_id = 'child'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(label, "City launch");
        assert!(rename_label_with_connection(&conn, "root", "Main copy").is_err());
        assert!(rename_label_with_connection(&conn, "child", "   ").is_err());
        assert!(rename_label_with_connection(&conn, "child", &"a".repeat(81)).is_err());
        Ok(())
    }

    #[test]
    fn only_main_ideas_are_valid_branch_creation_sources() -> Result<()> {
        let conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        db::init_schema(&conn)?;
        conn.execute_batch(
            "INSERT INTO documents(id,title,source_kind,draft_number,created_at,updated_at) VALUES
               ('root','Idea','draft',1,'now','now'),
               ('branch','Idea','draft',NULL,'now','now');
             INSERT INTO ideas(id,title,draft_number,active_document_id,created_at,updated_at)
               VALUES ('root','Idea',1,'branch','now','now');
             INSERT INTO document_branches(document_id,idea_id,parent_document_id,branch_number,working_mode,created_at) VALUES
               ('root','root',NULL,0,'feedback','now'),
               ('branch','root','root',1,'feedback','now');",
        )?;
        assert_eq!(
            creation_source(&conn, "root")?,
            ("root".into(), "Idea".into())
        );
        assert_eq!(
            creation_source(&conn, "branch").unwrap_err().to_string(),
            "Branches can only be created from the main idea."
        );
        assert!(creation_source(&conn, "missing").is_err());
        assert_eq!(
            conn.query_row("SELECT count(*) FROM document_branches", [], |row| row
                .get::<_, i64>(0))?,
            2
        );
        Ok(())
    }
}
