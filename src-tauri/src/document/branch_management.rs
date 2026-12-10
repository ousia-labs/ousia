use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use tauri::AppHandle;
use uuid::Uuid;

use super::{branches, types::BranchDeletionResult};
use crate::storage::{db, paths};

/// Structural operations share a lock; draft edits retain their document locks.
pub(super) fn with_tree_lock<T>(operation: impl FnOnce() -> Result<T>) -> Result<T> {
    static TREE: Mutex<()> = Mutex::new(());
    let _guard = TREE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    operation()
}

struct DeletePlan {
    idea_id: String,
    parent_id: String,
    active_id: String,
    ids: Vec<String>, // Children precede their parents to satisfy parent restrictions.
}

fn deletion_plan(conn: &Connection, branch_id: &str) -> Result<DeletePlan> {
    let (idea_id, parent_id, active_id): (String, Option<String>, String) = conn
        .query_row(
            "SELECT b.idea_id, b.parent_document_id, i.active_document_id
         FROM document_branches b JOIN ideas i ON i.id = b.idea_id WHERE b.document_id = ?",
            [branch_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?
        .context("Unknown branch.")?;
    let parent_id = parent_id
        .context("The main branch cannot be deleted separately; delete the idea instead.")?;
    let mut statement = conn.prepare(
        "WITH RECURSIVE subtree(id, depth) AS (
           SELECT document_id, 0 FROM document_branches WHERE document_id = ?
           UNION ALL
           SELECT b.document_id, subtree.depth + 1 FROM document_branches b
           JOIN subtree ON b.parent_document_id = subtree.id WHERE b.idea_id = ?
         ) SELECT id FROM subtree ORDER BY depth DESC, id",
    )?;
    let ids = statement
        .query_map(params![branch_id, &idea_id], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<String>>>()?;
    Ok(DeletePlan {
        idea_id,
        parent_id,
        active_id,
        ids,
    })
}

fn delete_with_transaction(
    tx: &Transaction<'_>,
    plan: &DeletePlan,
) -> Result<BranchDeletionResult> {
    let active_id = if plan.ids.contains(&plan.active_id) {
        &plan.parent_id
    } else {
        &plan.active_id
    };
    tx.execute(
        "UPDATE ideas SET active_document_id = ?, updated_at = ? WHERE id = ?",
        params![active_id, paths::now_iso(), &plan.idea_id],
    )?;
    for id in &plan.ids {
        ensure!(
            tx.execute("DELETE FROM documents WHERE id = ?", [id])? == 1,
            "Unknown branch document."
        );
    }
    Ok(BranchDeletionResult {
        idea_id: plan.idea_id.clone(),
        deleted_branch_ids: plan.ids.clone(),
        active_branch_id: active_id.clone(),
    })
}

pub struct BranchRemoval {
    pub result: BranchDeletionResult,
    pub threads: Vec<String>,
}

pub fn delete_branch(
    app: &AppHandle,
    branch_id: &str,
    cancel: impl Fn(&str),
) -> Result<BranchRemoval> {
    with_tree_lock(|| {
        let plan = deletion_plan(&db::open_db(app)?, branch_id)?;
        for id in &plan.ids {
            cancel(id);
        }
        let mut lock_ids = plan.ids.clone();
        lock_ids.sort();
        with_document_locks(&lock_ids, &mut || {
            let threads = branches::provider_threads(app, &plan.ids)?;
            let root = paths::documents_dir(app)?;
            let mut conn = db::open_db(app)?;
            let result = delete_staged(&mut conn, &root, &plan)?;
            Ok(BranchRemoval { result, threads })
        })
    })
}

fn delete_staged(
    conn: &mut Connection,
    root: &Path,
    plan: &DeletePlan,
) -> Result<BranchDeletionResult> {
    // Only UUID document directories are valid removal targets.
    for id in &plan.ids {
        Uuid::parse_str(id).context("Invalid branch document identity.")?;
    }
    let staging = root.join(format!(".deleted-branch-{}", Uuid::new_v4()));
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let operation = (|| {
        for id in &plan.ids {
            let directory = root.join(id);
            if directory.try_exists()? {
                fs::create_dir_all(&staging)?;
                let destination = staging.join(id);
                fs::rename(&directory, &destination)?;
                moved.push((directory, destination));
            }
        }
        let result = delete_with_transaction(&tx, plan)?;
        tx.commit()?;
        Ok(result)
    })();
    let result = match operation {
        Ok(result) => result,
        Err(error) => {
            for (original, staged) in moved.iter().rev() {
                fs::rename(staged, original).with_context(|| {
                    format!(
                    "Could not restore branch files from {} to {} after deletion failed: {error}",
                    staged.display(), original.display())
                })?;
            }
            if staging.exists() {
                fs::remove_dir(&staging)?;
            }
            return Err(error);
        }
    };
    if staging.exists() {
        if let Err(error) = fs::remove_dir_all(&staging) {
            eprintln!(
                "[branches] Deleted branch files remain in {}: {error}",
                staging.display()
            );
        }
    }
    Ok(result)
}

fn with_document_locks<T>(ids: &[String], operation: &mut dyn FnMut() -> Result<T>) -> Result<T> {
    match ids.split_first() {
        Some((id, remaining)) => super::with_lock(id, || with_document_locks(remaining, operation)),
        None => operation(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> Result<Connection> {
        let conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        db::init_schema(&conn)?;
        for (id, number) in [
            ("root", Some(1)),
            ("a", None),
            ("b", None),
            ("a1", None),
            ("a2", None),
            ("a11", None),
            ("other", Some(2)),
        ] {
            conn.execute("INSERT INTO documents(id,title,source_kind,draft_number,created_at,updated_at) VALUES (?,?,'draft',?,'now','now')", params![id, id, number])?;
        }
        conn.execute_batch("INSERT INTO ideas(id,title,draft_number,active_document_id,created_at,updated_at) VALUES
            ('root','Idea',1,'a11','now','now'), ('other','Other',2,'other','now','now');")?;
        for (id, idea, parent, number) in [
            ("root", "root", None, 0),
            ("a", "root", Some("root"), 1),
            ("b", "root", Some("root"), 2),
            ("a1", "root", Some("a"), 1),
            ("a2", "root", Some("a"), 2),
            ("a11", "root", Some("a1"), 1),
            ("other", "other", None, 0),
        ] {
            conn.execute("INSERT INTO document_branches(document_id,idea_id,parent_document_id,branch_number,working_mode,created_at) VALUES (?,?,?,?,'feedback','now')", params![id, idea, parent, number])?;
        }
        Ok(conn)
    }

    fn siblings(conn: &Connection, parent: &str) -> Result<Vec<String>> {
        let mut statement = conn.prepare("SELECT document_id FROM document_branches WHERE parent_document_id = ? ORDER BY branch_number")?;
        let ids = statement
            .query_map([parent], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(ids)
    }

    #[test]
    fn subtree_deletion_keeps_siblings_and_selects_surviving_parent() -> Result<()> {
        let mut conn = tree()?;
        conn.execute(
            "INSERT INTO document_conversations(document_id,state_json) VALUES ('a11','{}')",
            [],
        )?;
        let tx = conn.transaction()?;
        let plan = deletion_plan(&tx, "a")?;
        let result = delete_with_transaction(&tx, &plan)?;
        tx.commit()?;
        assert_eq!(result.active_branch_id, "root");
        assert_eq!(result.deleted_branch_ids.len(), 4);
        assert_eq!(siblings(&conn, "root")?, vec!["b"]);
        assert_eq!(
            conn.query_row("SELECT count(*) FROM documents", [], |r| r.get::<_, i64>(0))?,
            3
        );
        assert_eq!(
            conn.query_row("SELECT count(*) FROM document_conversations", [], |r| r
                .get::<_, i64>(0))?,
            0
        );
        assert_eq!(
            conn.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r
                .get::<_, i64>(
                0
            ))?,
            0
        );
        Ok(())
    }

    #[test]
    fn deleting_nested_branch_preserves_selection_outside_subtree_and_rejects_root() -> Result<()> {
        let mut conn = tree()?;
        assert!(deletion_plan(&conn, "root").is_err());
        assert!(deletion_plan(&conn, "missing").is_err());
        conn.execute(
            "UPDATE ideas SET active_document_id='b' WHERE id='root'",
            [],
        )?;
        let tx = conn.transaction()?;
        let result = delete_with_transaction(&tx, &deletion_plan(&tx, "a1")?)?;
        tx.commit()?;
        assert_eq!(result.active_branch_id, "b");
        assert_eq!(siblings(&conn, "a")?, vec!["a2"]);
        assert_eq!(siblings(&conn, "root")?, vec!["a", "b"]);
        Ok(())
    }

    #[test]
    fn deletion_rolls_back_if_any_document_is_protected() -> Result<()> {
        let mut conn = tree()?;
        conn.execute_batch("CREATE TRIGGER protect_a1 BEFORE DELETE ON documents WHEN OLD.id='a1' BEGIN SELECT RAISE(ABORT,'protected'); END;")?;
        let tx = conn.transaction()?;
        assert!(delete_with_transaction(&tx, &deletion_plan(&tx, "a")?).is_err());
        drop(tx);
        assert_eq!(siblings(&conn, "a1")?, vec!["a11"]);
        assert_eq!(
            conn.query_row(
                "SELECT active_document_id FROM ideas WHERE id='root'",
                [],
                |r| r.get::<_, String>(0)
            )?,
            "a11"
        );
        Ok(())
    }

    #[test]
    fn failed_deletion_restores_files_and_success_removes_only_subtree_files() -> Result<()> {
        let mut conn = tree()?;
        let branch_id = Uuid::new_v4().to_string();
        let child_id = Uuid::new_v4().to_string();
        for (id, parent, number) in [(&branch_id, "root", 3), (&child_id, branch_id.as_str(), 1)] {
            conn.execute("INSERT INTO documents(id,title,created_at,updated_at) VALUES (?,'Idea','now','now')", [id])?;
            conn.execute("INSERT INTO document_branches(document_id,idea_id,parent_document_id,branch_number,working_mode,created_at) VALUES (?,'root',?,?,'feedback','now')", params![id, parent, number])?;
        }
        conn.execute(
            "UPDATE ideas SET active_document_id=? WHERE id='root'",
            [&child_id],
        )?;
        let root = std::env::temp_dir().join(format!("ousia-branch-test-{}", Uuid::new_v4()));
        fs::create_dir(&root)?;
        let outcome = (|| -> Result<()> {
            for id in [branch_id.as_str(), child_id.as_str(), "sibling"] {
                fs::create_dir(root.join(id))?;
                fs::write(root.join(id).join("draft.md"), id)?;
            }
            conn.execute_batch(&format!("CREATE TRIGGER protect_branch BEFORE DELETE ON documents WHEN OLD.id='{branch_id}' BEGIN SELECT RAISE(ABORT,'protected'); END;"))?;
            let plan = deletion_plan(&conn, &branch_id)?;
            assert!(delete_staged(&mut conn, &root, &plan).is_err());
            assert_eq!(
                fs::read_to_string(root.join(&child_id).join("draft.md"))?,
                child_id
            );
            assert_eq!(
                fs::read_to_string(root.join(&branch_id).join("draft.md"))?,
                branch_id
            );
            assert_eq!(fs::read_dir(&root)?.count(), 3);
            assert_eq!(siblings(&conn, &branch_id)?, vec![child_id.clone()]);
            conn.execute_batch("DROP TRIGGER protect_branch")?;
            let result = delete_staged(&mut conn, &root, &plan)?;
            assert_eq!(result.active_branch_id, "root");
            assert!(!root.join(&branch_id).exists());
            assert!(!root.join(&child_id).exists());
            assert_eq!(
                fs::read_to_string(root.join("sibling/draft.md"))?,
                "sibling"
            );
            assert_eq!(fs::read_dir(&root)?.count(), 1);
            Ok(())
        })();
        fs::remove_dir_all(&root)?;
        outcome
    }
}
