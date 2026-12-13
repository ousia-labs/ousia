use std::{fs, path::Path};

use anyhow::Result;
use rusqlite::{params, Connection, TransactionBehavior};
use tauri::AppHandle;
use uuid::Uuid;

use crate::analysis::bundled::BundledAnalysis;
use crate::storage::{db, paths};

// Bump only for a new introduction, independently of app and analysis versions.
const BUNDLE_KEY: &str = "ousia-introduction:v2";
const UNVERSIONED_KEY: &str = "ousia-introduction";
const BUNDLE: &str = include_str!("welcome_bundle.json");

pub fn install(app: &AppHandle) -> Result<()> {
    install_with_connection(&mut db::open_db(app)?, &paths::documents_dir(app)?)?;
    Ok(())
}

fn install_with_connection(conn: &mut Connection, documents: &Path) -> Result<Option<String>> {
    let transaction = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let installed: bool = transaction.query_row(
        "SELECT EXISTS(SELECT 1 FROM bundled_documents WHERE bundle_key = ?)",
        [BUNDLE_KEY],
        |row| row.get(0),
    )?;
    if installed {
        return Ok(None);
    }

    let bundle = BundledAnalysis::read(BUNDLE)?;
    // Both editions shipped under the same key. Identify the original snapshot
    // even after edits or a later analysis. A deleted copy stays deleted.
    let adopted = transaction.execute(
        "INSERT INTO bundled_documents(bundle_key, document_id, installed_at)
         SELECT ?1, b.document_id, b.installed_at FROM bundled_documents b
         WHERE b.bundle_key = ?2 AND (
           NOT EXISTS (SELECT 1 FROM documents WHERE id = b.document_id)
           OR EXISTS (
             SELECT 1 FROM analysis_snapshots s
             WHERE s.document_id = b.document_id AND s.created_at = b.installed_at
               AND s.source_text = ?3
           )
         )",
        params![BUNDLE_KEY, UNVERSIONED_KEY, &bundle.content],
    )?;
    if adopted > 0 {
        transaction.commit()?;
        return Ok(None);
    }

    let id = Uuid::new_v4().to_string();
    let now = paths::now_iso();
    let directory = documents.join(&id);
    fs::create_dir_all(documents)?;
    fs::create_dir(&directory)?;
    let result = (|| -> Result<()> {
        fs::write(directory.join("draft.md"), &bundle.content)?;
        let number = db::allocate_draft_number(&transaction)?;
        transaction.execute(
            "INSERT INTO documents(id, title, source_kind, draft_number, created_at, updated_at)
             VALUES (?, ?, 'draft', ?, ?, ?)",
            params![&id, &bundle.title, number, &now, &now],
        )?;
        super::branches::register_root(&transaction, &id, &bundle.title, number, &now)?;
        bundle.persist(&transaction, &id, &now)?;
        transaction.execute(
            "INSERT INTO bundled_documents(bundle_key, document_id, installed_at) VALUES (?, ?, ?)",
            params![BUNDLE_KEY, &id, &now],
        )?;
        transaction.commit()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&directory);
    }
    result?;
    Ok(Some(id))
}

#[cfg(test)]
#[path = "welcome_tests.rs"]
mod tests;
