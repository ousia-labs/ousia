use std::fs;

use anyhow::{anyhow, Result};
use rusqlite::{params, OptionalExtension};
use tauri::AppHandle;

pub(crate) mod article;
pub(crate) mod branch_management;
pub(crate) mod branches;
pub(crate) mod export;
pub(crate) mod ordering;
pub(crate) mod types;
pub(crate) mod welcome;

pub(crate) fn with_lock<T>(id: &str, operation: impl FnOnce() -> Result<T>) -> Result<T> {
    use std::sync::{Arc, Mutex, OnceLock, Weak};
    static LOCKS: OnceLock<Mutex<std::collections::HashMap<String, Weak<Mutex<()>>>>> =
        OnceLock::new();
    let lock = {
        let mut locks = LOCKS
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        locks.retain(|_, lock| lock.strong_count() > 0);
        if let Some(lock) = locks.get(id).and_then(Weak::upgrade) {
            lock
        } else {
            let lock = Arc::new(Mutex::new(()));
            locks.insert(id.to_owned(), Arc::downgrade(&lock));
            lock
        }
    };
    let _guard = lock.lock().unwrap_or_else(|p| p.into_inner());
    operation()
}

use self::types::DocumentListItem;
use crate::storage::db;
use crate::storage::paths;

pub fn list_documents(app: &AppHandle) -> Result<Vec<DocumentListItem>> {
    let conn = db::open_db(app)?;
    let pending = conn
        .prepare("SELECT document_id FROM guided_revision_journal")?
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    for id in pending {
        with_lock(&id, || crate::guided_revision::recover(app, &id))?;
    }
    drop(conn);
    branches::list(app)
}

pub(crate) use ousia_app_core::document::validate_title as validated_document_title;

pub fn create_document(app: &AppHandle, document_id: &str, title: &str) -> Result<i64> {
    branch_management::with_tree_lock(|| create_document_unlocked(app, document_id, title))
}

fn create_document_unlocked(app: &AppHandle, document_id: &str, title: &str) -> Result<i64> {
    let now = paths::now_iso();
    let title = validated_document_title(title)?;
    fs::create_dir_all(paths::document_dir(app, document_id)?)?;
    fs::write(paths::draft_path(app, document_id)?, "")?;

    let mut conn = db::open_db(app)?;
    let transaction = conn.transaction()?;
    let existing_number = transaction
        .query_row(
            "SELECT draft_number FROM documents WHERE id = ?",
            [document_id],
            |row| row.get::<_, Option<i64>>(0),
        )
        .optional()?
        .flatten();
    let draft_number = match existing_number {
        Some(number) => number,
        None => db::allocate_draft_number(&transaction)?,
    };
    transaction.execute(
        r#"
        INSERT INTO documents (
          id, title, source_kind, draft_number, current_assessment_run_id,
          created_at, updated_at
        ) VALUES (?, ?, 'draft', ?, NULL, ?, ?)
        ON CONFLICT(id) DO UPDATE SET
          title = excluded.title,
          source_kind = excluded.source_kind,
          draft_number = excluded.draft_number,
          updated_at = excluded.updated_at
        "#,
        params![document_id, title, draft_number, now, now],
    )?;
    branches::register_root(&transaction, document_id, &title, draft_number, &now)?;
    transaction.commit()?;
    Ok(draft_number)
}

pub fn load_draft(app: &AppHandle, document_id: &str) -> Result<String> {
    with_lock(document_id, || {
        crate::guided_revision::recover(app, document_id)?;
        load_draft_unlocked(app, document_id)
    })
}

fn load_draft_unlocked(app: &AppHandle, document_id: &str) -> Result<String> {
    let path = paths::draft_path(app, document_id)?;
    if !path.exists() {
        return Ok(String::new());
    }
    Ok(fs::read_to_string(path)?)
}

pub(crate) fn load_document_title(app: &AppHandle, document_id: &str) -> Result<String> {
    let conn = db::open_db(app)?;
    Ok(conn.query_row(
        "SELECT COALESCE(idea.title, document.title)
         FROM documents AS document
         LEFT JOIN document_branches AS branch ON branch.document_id = document.id
         LEFT JOIN ideas AS idea ON idea.id = branch.idea_id
         WHERE document.id = ?",
        [document_id],
        |row| row.get(0),
    )?)
}

pub(crate) fn save_draft_checked(
    app: &AppHandle,
    document_id: &str,
    content: &str,
    title: &str,
    expected: &str,
) -> Result<String> {
    with_lock(document_id, || {
        crate::guided_revision::recover(app, document_id)?;
        let previous_title = load_document_title(app, document_id)?;
        let before = crate::guided_revision::GuidedDocument::new(
            previous_title,
            load_draft_unlocked(app, document_id)?,
        );
        if expected != before.revision {
            return Err(anyhow!("guided.documentChanged"));
        }
        save_draft_unlocked(app, document_id, content, title)?;
        Ok(crate::guided_revision::GuidedDocument::new(
            validated_document_title(title)?,
            content.into(),
        )
        .revision)
    })
}

fn save_draft_unlocked(
    app: &AppHandle,
    document_id: &str,
    content: &str,
    title: &str,
) -> Result<()> {
    let next_title = validated_document_title(title)?;
    fs::create_dir_all(paths::document_dir(app, document_id)?)?;
    fs::write(paths::draft_path(app, document_id)?, content)?;

    let mut conn = db::open_db(app)?;
    let transaction = conn.transaction()?;
    let now = paths::now_iso();
    let previous_title: String = transaction.query_row(
        "SELECT COALESCE(idea.title, document.title)
         FROM documents AS document
         LEFT JOIN document_branches AS branch ON branch.document_id = document.id
         LEFT JOIN ideas AS idea ON idea.id = branch.idea_id
         WHERE document.id = ?",
        [document_id],
        |row| row.get(0),
    )?;
    let existing_number = transaction
        .query_row(
            "SELECT draft_number FROM documents WHERE id = ?",
            [document_id],
            |row| row.get::<_, Option<i64>>(0),
        )
        .optional()?;
    let draft_number = match existing_number {
        Some(number) => number,
        None => Some(db::allocate_draft_number(&transaction)?),
    };
    transaction.execute(
        r#"
        INSERT INTO documents (
          id, title, source_kind, draft_number, current_assessment_run_id,
          created_at, updated_at
        ) VALUES (?, ?, 'draft', ?, NULL, ?, ?)
        ON CONFLICT(id) DO UPDATE SET
          title = excluded.title,
          source_kind = excluded.source_kind,
          draft_number = excluded.draft_number,
          updated_at = excluded.updated_at
        "#,
        params![document_id, next_title, draft_number, now, now],
    )?;
    if previous_title != next_title {
        branches::set_shared_title(&transaction, document_id, &next_title, &now)?;
    }
    transaction.commit()?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validated_document_title;

    #[test]
    fn document_title_validation_trims_and_accepts_boundaries() {
        assert_eq!(validated_document_title("   ").unwrap(), "");
        assert_eq!(validated_document_title("  abc  ").unwrap(), "abc");
        assert!(validated_document_title(&"a".repeat(80)).is_ok());
    }

    #[test]
    fn document_title_validation_rejects_out_of_range_titles() {
        assert!(validated_document_title(&"a".repeat(81)).is_err());
    }

    #[test]
    fn document_title_validation_counts_unicode_characters() {
        assert!(validated_document_title("文書名").is_ok());
    }
}
