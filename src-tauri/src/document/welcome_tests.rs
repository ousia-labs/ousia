use super::*;
use crate::analysis::types::AnalysisConversationState;
use crate::guided_revision::GuidedConversation;
use serde_json::Value;
use std::path::PathBuf;

struct TestStorage(PathBuf);

impl TestStorage {
    fn new() -> Result<Self> {
        let root = std::env::temp_dir().join(format!("ousia-welcome-test-{}", Uuid::new_v4()));
        fs::create_dir(&root)?;
        Ok(Self(root))
    }

    fn open(&self) -> Result<Connection> {
        let conn = Connection::open(self.0.join("test.sqlite3"))?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        db::init_schema(&conn)?;
        Ok(conn)
    }

    fn documents(&self) -> PathBuf {
        self.0.join("documents")
    }
}

impl Drop for TestStorage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn count(conn: &Connection, table: &str) -> Result<i64> {
    Ok(
        conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
            row.get(0)
        })?,
    )
}

fn unversioned_install(conn: &mut Connection, storage: &TestStorage) -> Result<String> {
    let id = install_with_connection(conn, &storage.documents())?.unwrap();
    conn.execute(
        "UPDATE bundled_documents SET bundle_key = ? WHERE document_id = ?",
        params![UNVERSIONED_KEY, id],
    )?;
    Ok(id)
}

#[test]
fn older_edition_gets_a_separate_introduction_once() -> Result<()> {
    let storage = TestStorage::new()?;
    let mut conn = storage.open()?;
    let old = unversioned_install(&mut conn, &storage)?;
    let draft = storage.documents().join(&old).join("draft.md");
    // Both editions shared an installation key. The user has since edited
    // the older one and given it the same title as the new edition.
    let original = "Earlier introduction";
    conn.execute(
        "UPDATE analysis_snapshots SET source_text = ?, draft_hash = ? WHERE document_id = ?",
        params![original, paths::draft_hash(original), old],
    )?;
    fs::write(&draft, "My changes to the first edition")?;
    let new = install_with_connection(&mut conn, &storage.documents())?.unwrap();
    assert_ne!(old, new);
    drop(conn);

    let mut conn = storage.open()?;
    assert!(install_with_connection(&mut conn, &storage.documents())?.is_none());
    let list = crate::document::branches::list_from_connection(&conn)?;
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].id, new);
    assert_eq!(list[1].id, old);
    assert_eq!(
        fs::read_to_string(draft)?,
        "My changes to the first edition"
    );
    assert_eq!(
        fs::read_to_string(storage.documents().join(&new).join("draft.md"))?,
        BundledAnalysis::read(BUNDLE)?.content
    );
    assert_eq!(count(&conn, "analysis_snapshots")?, 2);
    assert_eq!(count(&conn, "feedback_items")?, 12);
    assert_eq!(count(&conn, "document_conversations")?, 2);
    assert_eq!(count(&conn, "bundled_documents")?, 2);
    Ok(())
}

#[test]
fn current_unversioned_edition_is_recognized_after_edits_and_renaming() -> Result<()> {
    let storage = TestStorage::new()?;
    let mut conn = storage.open()?;
    let id = unversioned_install(&mut conn, &storage)?;
    let draft = storage.documents().join(&id).join("draft.md");
    fs::write(&draft, "Personal notes")?;
    conn.execute(
        "UPDATE documents SET title = 'Notes', current_analysis_snapshot_id = NULL WHERE id = ?",
        [&id],
    )?;
    conn.execute("UPDATE ideas SET title = 'Notes' WHERE id = ?", [&id])?;
    assert!(install_with_connection(&mut conn, &storage.documents())?.is_none());
    let adopted: String = conn.query_row(
        "SELECT document_id FROM bundled_documents WHERE bundle_key = ?",
        [BUNDLE_KEY],
        |row| row.get(0),
    )?;
    assert_eq!(adopted, id);
    assert_eq!(count(&conn, "documents")?, 1);
    assert_eq!(fs::read_to_string(draft)?, "Personal notes");
    assert_eq!(
        crate::document::branches::list_from_connection(&conn)?[0].title,
        "Notes"
    );
    Ok(())
}

#[test]
fn deleted_unversioned_introduction_stays_deleted() -> Result<()> {
    let storage = TestStorage::new()?;
    let mut conn = storage.open()?;
    let id = unversioned_install(&mut conn, &storage)?;
    conn.execute("DELETE FROM ideas WHERE id = ?", [&id])?;
    conn.execute("DELETE FROM documents WHERE id = ?", [&id])?;
    fs::remove_dir_all(storage.documents().join(&id))?;
    assert!(install_with_connection(&mut conn, &storage.documents())?.is_none());
    assert_eq!(count(&conn, "documents")?, 0);
    assert_eq!(fs::read_dir(storage.documents())?.count(), 0);
    Ok(())
}

#[test]
fn install_and_reload_preserve_a_complete_offline_analysis() -> Result<()> {
    let storage = TestStorage::new()?;
    let mut conn = storage.open()?;
    let id = install_with_connection(&mut conn, &storage.documents())?.unwrap();
    let bundle: Value = serde_json::from_str(BUNDLE)?;
    assert_eq!(
        fs::read_to_string(storage.documents().join(&id).join("draft.md"))?,
        bundle["content"]
    );
    let (snapshot, hash, source, payload, revealed): (String, String, String, String, bool) = conn.query_row(
        "SELECT s.id, s.draft_hash, s.source_text, s.internal_analysis_json, s.overview_revealed
         FROM documents d JOIN analysis_snapshots s ON s.id = d.current_analysis_snapshot_id
         WHERE d.id = ?", [&id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
    )?;
    assert_eq!(hash, paths::draft_hash(&source));
    assert!(!revealed);
    let payload: Value = serde_json::from_str(&payload)?;
    assert_eq!(payload["argumentAnalysis"], bundle["argumentAnalysis"]);
    assert_eq!(payload["overview"], bundle["overview"]);
    assert_eq!(payload["guidedOpening"], bundle["guidedOpening"]);
    for key in [
        "rawArgumentResponse",
        "rawDiagnosticResponse",
        "rawExpressionResponse",
    ] {
        assert_eq!(payload[key], "");
    }
    assert_eq!(count(&conn, "feedback_items")?, 6);
    assert_eq!(count(&conn, "assessment_runs")?, 1);
    assert_eq!(count(&conn, "analysis_snapshots")?, 1);
    assert_eq!(count(&conn, "analysis_conversation_message_reveals")?, 0);
    assert_eq!(count(&conn, "document_conversations")?, 1);
    let conversations = conn
        .prepare("SELECT state_json FROM analysis_conversations")?
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    assert_eq!(conversations.len(), 6);
    for json in conversations {
        let state: AnalysisConversationState = serde_json::from_str(&json)?;
        assert_eq!(state.document_id, id);
        assert_eq!(state.snapshot_id, snapshot);
        assert_eq!(state.messages.len(), 1);
        assert_eq!(state.messages[0].role, "assistant");
        assert!(state.revealed_message_ids.is_empty());
        for reference in &state.messages[0].references {
            assert_eq!(reference.document_revision, hash);
            assert!(reference
                .targets
                .iter()
                .all(|target| source.contains(&target.text)));
        }
    }
    let guided: String = conn.query_row(
        "SELECT state_json FROM guided_sessions WHERE document_id = ?",
        [&id],
        |row| row.get(0),
    )?;
    let cycle = crate::conversation::load(&conn, &id, &snapshot)?;
    let guided: GuidedConversation = serde_json::from_str(&guided)?;
    assert_eq!(guided.document_id, id);
    assert_eq!(guided.snapshot_id, snapshot);
    assert_eq!(guided.messages.len(), 1);
    assert!(guided.proposals.is_empty() && guided.revealed_message_ids.is_empty());
    assert!(cycle.binding.is_none());
    drop(conn);
    let mut conn = storage.open()?;
    assert!(install_with_connection(&mut conn, &storage.documents())?.is_none());
    assert_eq!(count(&conn, "documents")?, 1);
    assert_eq!(count(&conn, "analysis_snapshots")?, 1);
    Ok(())
}

#[test]
fn upgrades_preserve_existing_work_and_intro_edits_and_deletion() -> Result<()> {
    let storage = TestStorage::new()?;
    let mut conn = storage.open()?;
    conn.execute_batch(
        "INSERT INTO documents(id, title, created_at, updated_at)
        VALUES ('existing', 'My draft', 'before', 'before')",
    )?;
    db::init_schema(&conn)?;
    let id = install_with_connection(&mut conn, &storage.documents())?.unwrap();
    assert_eq!(count(&conn, "documents")?, 2);
    let title: String = conn.query_row(
        "SELECT title FROM documents WHERE id = 'existing'",
        [],
        |r| r.get(0),
    )?;
    assert_eq!(title, "My draft");
    let draft = storage.documents().join(&id).join("draft.md");
    fs::write(&draft, "My edited introduction")?;
    assert!(install_with_connection(&mut conn, &storage.documents())?.is_none());
    assert_eq!(fs::read_to_string(&draft)?, "My edited introduction");
    conn.execute("DELETE FROM ideas WHERE id = ?", [&id])?;
    conn.execute("DELETE FROM documents WHERE id = ?", [&id])?;
    fs::remove_dir_all(draft.parent().unwrap())?;
    drop(conn);
    let mut conn = storage.open()?;
    assert!(install_with_connection(&mut conn, &storage.documents())?.is_none());
    assert_eq!(count(&conn, "documents")?, 1);
    assert_eq!(count(&conn, "bundled_documents")?, 1);
    Ok(())
}

#[test]
fn failed_installation_rolls_back_and_can_retry() -> Result<()> {
    let storage = TestStorage::new()?;
    let mut conn = storage.open()?;
    conn.execute_batch(
        "CREATE TRIGGER fail_welcome BEFORE INSERT ON bundled_documents
        BEGIN SELECT RAISE(ABORT, 'test failure'); END;",
    )?;
    assert!(install_with_connection(&mut conn, &storage.documents()).is_err());
    for table in [
        "documents",
        "ideas",
        "assessment_runs",
        "analysis_snapshots",
        "feedback_items",
        "analysis_conversations",
        "guided_sessions",
        "bundled_documents",
    ] {
        assert_eq!(count(&conn, table)?, 0, "{table}");
    }
    assert_eq!(fs::read_dir(storage.documents())?.count(), 0);
    conn.execute_batch("DROP TRIGGER fail_welcome")?;
    assert!(install_with_connection(&mut conn, &storage.documents())?.is_some());
    Ok(())
}

#[test]
fn invalid_bundle_versions_and_sources_are_rejected() -> Result<()> {
    let mut bundle: Value = serde_json::from_str(BUNDLE)?;
    bundle["analysisVersion"] = 0.into();
    assert!(BundledAnalysis::read(&bundle.to_string()).is_err());
    let mut bundle: Value = serde_json::from_str(BUNDLE)?;
    bundle["content"] = "Different source text".into();
    assert!(BundledAnalysis::read(&bundle.to_string()).is_err());
    Ok(())
}
