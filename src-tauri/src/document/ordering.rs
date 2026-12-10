use std::collections::HashSet;

use anyhow::{ensure, Result};
use rusqlite::{params, Connection, TransactionBehavior};
use tauri::AppHandle;

use crate::storage::db;

pub fn save_ideas(app: &AppHandle, ids: &[String]) -> Result<()> {
    super::branch_management::with_tree_lock(|| reorder(&mut db::open_db(app)?, None, ids))
}

pub fn save_branches(app: &AppHandle, parent_id: &str, ids: &[String]) -> Result<()> {
    super::branch_management::with_tree_lock(|| {
        reorder(&mut db::open_db(app)?, Some(parent_id), ids)
    })
}

pub(super) fn prepend_idea(conn: &Connection, id: &str) -> Result<()> {
    conn.execute(
        "UPDATE ideas SET sidebar_position = sidebar_position + 1 WHERE id != ?",
        [id],
    )?;
    conn.execute("UPDATE ideas SET sidebar_position = 0 WHERE id = ?", [id])?;
    Ok(())
}

pub(super) fn append_branch(conn: &Connection, id: &str) -> Result<()> {
    conn.execute(
        "UPDATE document_branches SET sidebar_position = (
           SELECT COALESCE(MAX(sibling.sidebar_position), -1) + 1
           FROM document_branches sibling
           WHERE sibling.parent_document_id = document_branches.parent_document_id
             AND sibling.idea_id = document_branches.idea_id AND sibling.document_id != ?
         ) WHERE document_id = ?",
        params![id, id],
    )?;
    Ok(())
}

fn reorder(conn: &mut Connection, parent_id: Option<&str>, ids: &[String]) -> Result<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let current = if let Some(parent_id) = parent_id {
        let root_count: i64 = tx.query_row(
            "SELECT COUNT(*) FROM document_branches WHERE document_id = ? AND parent_document_id IS NULL",
            [parent_id], |row| row.get(0),
        )?;
        ensure!(root_count == 1, "Unknown main item.");
        let mut statement = tx.prepare(
            "SELECT document_id FROM document_branches
             WHERE parent_document_id = ? ORDER BY sidebar_position, document_id",
        )?;
        let ids = statement
            .query_map([parent_id], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        ids
    } else {
        let mut statement = tx.prepare("SELECT id FROM ideas ORDER BY sidebar_position, id")?;
        let ids = statement
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        ids
    };
    let requested: HashSet<_> = ids.iter().collect();
    ensure!(
        requested.len() == ids.len()
            && ids.len() == current.len()
            && current.iter().all(|id| requested.contains(id)),
        "The item list changed. Reload it before reordering."
    );
    if current != ids {
        let query = if parent_id.is_some() {
            "UPDATE document_branches SET sidebar_position = ? WHERE document_id = ?"
        } else {
            "UPDATE ideas SET sidebar_position = ? WHERE id = ?"
        };
        for (position, id) in ids.iter().enumerate() {
            ensure!(
                tx.execute(query, params![position as i64, id])? == 1,
                "Unknown item."
            );
        }
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
#[path = "ordering_tests.rs"]
mod tests;
