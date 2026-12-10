use std::{fs, io::Write, path::Path};

use anyhow::{bail, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use super::{GuidedConversation, GuidedDocument};
use crate::storage::{db, paths};

#[derive(Serialize, Deserialize)]
pub struct Operation {
    pub before: GuidedDocument,
    pub after: GuidedDocument,
    pub conversation: GuidedConversation,
}

pub fn read_document(app: &AppHandle, id: &str) -> Result<GuidedDocument> {
    let conn = db::open_db(app)?;
    let title: String = conn.query_row(
        "SELECT title FROM documents WHERE id = ? AND source_kind = 'draft'",
        [id],
        |row| row.get(0),
    )?;
    let content = fs::read_to_string(paths::draft_path(app, id)?)?;
    Ok(GuidedDocument::new(title, content))
}

pub fn read(conn: &Connection, id: &str) -> Result<Option<GuidedConversation>> {
    let json: Option<String> = conn
        .query_row(
            "SELECT state_json FROM guided_sessions WHERE document_id = ?",
            [id],
            |row| row.get(0),
        )
        .optional()?;
    json.map(|json| serde_json::from_str(&json).map_err(Into::into))
        .transpose()
}

pub fn write(conn: &Connection, state: &GuidedConversation) -> Result<()> {
    conn.execute(
        "INSERT INTO guided_sessions(document_id, state_json) VALUES (?, ?)
        ON CONFLICT(document_id) DO UPDATE SET state_json = excluded.state_json",
        params![state.document_id, serde_json::to_string(state)?],
    )?;
    Ok(())
}

pub fn atomic_write(path: &Path, content: &str) -> Result<()> {
    let temporary = path.with_extension(format!("tmp-{}", uuid::Uuid::new_v4()));
    let result = (|| -> Result<()> {
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary)?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temporary, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

pub fn finish_operation(
    conn: &mut Connection,
    path: &Path,
    id: &str,
    operation: &Operation,
) -> Result<()> {
    let title: String =
        conn.query_row("SELECT title FROM documents WHERE id = ?", [id], |row| {
            row.get(0)
        })?;
    let content = fs::read_to_string(path)?;
    if (content != operation.before.content && content != operation.after.content)
        || (title != operation.before.title && title != operation.after.title)
    {
        bail!("guided.recoveryConflict");
    }
    atomic_write(path, &operation.after.content)?;
    let tx = conn.transaction()?;
    let current_title: String = tx.query_row(
        "SELECT COALESCE(idea.title, document.title)
         FROM documents AS document
         LEFT JOIN document_branches AS branch ON branch.document_id = document.id
         LEFT JOIN ideas AS idea ON idea.id = branch.idea_id
         WHERE document.id = ?",
        [id],
        |row| row.get(0),
    )?;
    let updated_at = paths::now_iso();
    if current_title != operation.after.title {
        crate::document::branches::set_shared_title(&tx, id, &operation.after.title, &updated_at)?;
    } else {
        tx.execute(
            "UPDATE documents SET updated_at = ? WHERE id = ?",
            params![&updated_at, id],
        )?;
    }
    write(&tx, &operation.conversation)?;
    tx.execute(
        "DELETE FROM guided_revision_journal WHERE document_id = ?",
        [id],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn recover(app: &AppHandle, id: &str) -> Result<()> {
    let mut conn = db::open_db(app)?;
    let json: Option<String> = conn
        .query_row(
            "SELECT operation_json FROM guided_revision_journal WHERE document_id = ?",
            [id],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(json) = json {
        let operation: Operation = serde_json::from_str(&json)?;
        finish_operation(&mut conn, &paths::draft_path(app, id)?, id, &operation)?;
    }
    Ok(())
}

pub fn commit(app: &AppHandle, id: &str, operation: Operation) -> Result<()> {
    let mut conn = db::open_db(app)?;
    conn.execute(
        "INSERT INTO guided_revision_journal(document_id, operation_json) VALUES (?, ?)",
        params![id, serde_json::to_string(&operation)?],
    )?;
    finish_operation(&mut conn, &paths::draft_path(app, id)?, id, &operation)
}
