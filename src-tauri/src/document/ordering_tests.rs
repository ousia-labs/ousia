use super::*;
use crate::document::branches;

fn seeded() -> Result<Connection> {
    let mut conn = Connection::open_in_memory()?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    db::init_schema(&conn)?;
    seed(&mut conn)?;
    Ok(conn)
}

fn seed(conn: &mut Connection) -> Result<()> {
    for (id, number, created) in [("a", 1, "2026-01-01"), ("b", 2, "2026-02-01")] {
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO documents(id,title,draft_number,created_at,updated_at) VALUES (?,'Idea',?,?,?)",
            params![id, number, created, created],
        )?;
        branches::register_root(&tx, id, "Idea", number, created)?;
        tx.commit()?;
    }
    for (id, root, number) in [("a1", "a", 1), ("a2", "a", 2), ("b1", "b", 1)] {
        conn.execute(
            "INSERT INTO documents(id,title,created_at,updated_at) VALUES (?,'Idea','now','now')",
            [id],
        )?;
        conn.execute(
            "INSERT INTO document_branches(document_id,idea_id,parent_document_id,branch_number,label,working_mode,created_at)
             VALUES (?,?,?,?,?,'guided','now')", params![id, root, root, number, id],
        )?;
        append_branch(conn, id)?;
    }
    Ok(())
}

fn ids(conn: &Connection, parent: Option<&str>) -> Result<Vec<String>> {
    let query = if parent.is_some() {
        "SELECT document_id FROM document_branches WHERE parent_document_id = ? ORDER BY sidebar_position, document_id"
    } else {
        "SELECT id FROM ideas ORDER BY sidebar_position, id"
    };
    let mut statement = conn.prepare(query)?;
    let values = if let Some(parent) = parent {
        statement
            .query_map([parent], |row| row.get(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?
    } else {
        statement
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?
    };
    Ok(values)
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

#[test]
fn saves_both_scopes_without_changing_identity_or_document_state() -> Result<()> {
    let mut conn = seeded()?;
    conn.execute(
        "UPDATE ideas SET active_document_id = 'a2' WHERE id = 'a'",
        [],
    )?;
    reorder(&mut conn, None, &strings(&["a", "b"]))?;
    reorder(&mut conn, Some("a"), &strings(&["a2", "a1"]))?;
    assert_eq!(ids(&conn, None)?, strings(&["a", "b"]));
    assert_eq!(ids(&conn, Some("a"))?, strings(&["a2", "a1"]));
    assert_eq!(ids(&conn, Some("b"))?, strings(&["b1"]));
    let listed = branches::list_from_connection(&conn)?;
    assert_eq!(
        listed
            .iter()
            .map(|idea| idea.id.as_str())
            .collect::<Vec<_>>(),
        ["a", "b"]
    );
    assert_eq!(
        listed[0]
            .branches
            .iter()
            .map(|branch| branch.id.as_str())
            .collect::<Vec<_>>(),
        ["a", "a2", "a1"]
    );
    let state: (String, i64, String, String) = conn.query_row(
        "SELECT active_document_id,draft_number,created_at,updated_at FROM ideas WHERE id = 'a'",
        [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    )?;
    assert_eq!(
        state,
        ("a2".into(), 1, "2026-01-01".into(), "2026-01-01".into())
    );
    let branch: (String, i64, String, String) = conn.query_row(
        "SELECT parent_document_id,branch_number,label,working_mode FROM document_branches WHERE document_id = 'a2'", [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    )?;
    assert_eq!(branch, ("a".into(), 2, "a2".into(), "guided".into()));
    Ok(())
}

#[test]
fn rejects_missing_duplicate_unknown_root_and_foreign_ids_without_writes() -> Result<()> {
    let mut conn = seeded()?;
    for invalid in [
        vec!["a1"],
        vec!["a1", "a1"],
        vec!["a1", "missing"],
        vec!["a", "a1"],
        vec!["a1", "b1"],
    ] {
        assert!(reorder(&mut conn, Some("a"), &strings(&invalid)).is_err());
        assert_eq!(ids(&conn, Some("a"))?, strings(&["a1", "a2"]));
    }
    assert!(reorder(&mut conn, Some("a1"), &[]).is_err());
    assert!(reorder(&mut conn, Some("missing"), &[]).is_err());
    assert!(reorder(&mut conn, None, &strings(&["a", "a1"])).is_err());
    assert!(reorder(&mut conn, None, &strings(&["a"])).is_err());
    assert_eq!(ids(&conn, None)?, strings(&["b", "a"]));
    Ok(())
}

#[test]
fn update_failure_rolls_back_and_no_op_performs_no_updates() -> Result<()> {
    let mut conn = seeded()?;
    conn.execute_batch(
        "CREATE TRIGGER reject_second BEFORE UPDATE OF sidebar_position ON ideas
      WHEN NEW.id = 'b' BEGIN SELECT RAISE(ABORT, 'simulated failure'); END;",
    )?;
    reorder(&mut conn, None, &strings(&["b", "a"]))?;
    assert!(reorder(&mut conn, None, &strings(&["a", "b"])).is_err());
    assert_eq!(ids(&conn, None)?, strings(&["b", "a"]));
    Ok(())
}

#[test]
fn initializes_previous_visible_order_only_once_and_new_items_keep_order() -> Result<()> {
    let mut conn = seeded()?;
    conn.execute_batch(
        "UPDATE ideas SET sidebar_position = 0;
      UPDATE document_branches SET sidebar_position = 0; UPDATE schema_version SET version = 28;",
    )?;
    db::init_schema(&conn)?;
    assert_eq!(ids(&conn, None)?, strings(&["b", "a"]));
    assert_eq!(ids(&conn, Some("a"))?, strings(&["a1", "a2"]));
    reorder(&mut conn, None, &strings(&["a", "b"]))?;
    reorder(&mut conn, Some("a"), &strings(&["a2", "a1"]))?;
    db::init_schema(&conn)?;
    assert_eq!(ids(&conn, None)?, strings(&["a", "b"]));
    assert_eq!(ids(&conn, Some("a"))?, strings(&["a2", "a1"]));
    let tx = conn.transaction()?;
    tx.execute("INSERT INTO documents(id,title,draft_number,created_at,updated_at) VALUES ('c','Idea',3,'now','now')", [])?;
    branches::register_root(&tx, "c", "Idea", 3, "now")?;
    tx.commit()?;
    assert_eq!(ids(&conn, None)?, strings(&["c", "a", "b"]));
    conn.execute(
        "INSERT INTO documents(id,title,created_at,updated_at) VALUES ('a3','Idea','now','now')",
        [],
    )?;
    conn.execute("INSERT INTO document_branches(document_id,idea_id,parent_document_id,branch_number,created_at) VALUES ('a3','a','a',3,'now')", [])?;
    append_branch(&conn, "a3")?;
    assert_eq!(ids(&conn, Some("a"))?, strings(&["a2", "a1", "a3"]));
    conn.execute("DELETE FROM documents WHERE id = 'a1'", [])?;
    assert_eq!(ids(&conn, Some("a"))?, strings(&["a2", "a3"]));
    Ok(())
}

#[test]
fn persists_when_reopening_an_isolated_database() -> Result<()> {
    let directory = std::env::temp_dir().join(format!("ousia-ordering-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&directory)?;
    let path = directory.join("test.sqlite");
    let result = (|| -> Result<()> {
        let mut conn = Connection::open(&path)?;
        db::init_schema(&conn)?;
        seed(&mut conn)?;
        reorder(&mut conn, None, &strings(&["a", "b"]))?;
        reorder(&mut conn, Some("a"), &strings(&["a2", "a1"]))?;
        drop(conn);
        let conn = Connection::open(&path)?;
        db::init_schema(&conn)?;
        assert_eq!(ids(&conn, None)?, strings(&["a", "b"]));
        assert_eq!(ids(&conn, Some("a"))?, strings(&["a2", "a1"]));
        Ok(())
    })();
    std::fs::remove_dir_all(&directory)?;
    result
}
