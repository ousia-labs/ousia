use anyhow::Result;
use rusqlite::Connection;

/// Establish the existing visible order once, without changing stable numbers.
pub(super) fn initialize(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "WITH positions AS (
           SELECT id, ROW_NUMBER() OVER (ORDER BY created_at DESC, rowid DESC) - 1 AS position
           FROM ideas
         ) UPDATE ideas SET sidebar_position = (SELECT position FROM positions WHERE positions.id = ideas.id);
         WITH positions AS (
           SELECT document_id, ROW_NUMBER() OVER (
             PARTITION BY idea_id, parent_document_id ORDER BY branch_number, document_id
           ) - 1 AS position FROM document_branches
         ) UPDATE document_branches SET sidebar_position = (
           SELECT position FROM positions WHERE positions.document_id = document_branches.document_id
         );",
    )?;
    Ok(())
}
