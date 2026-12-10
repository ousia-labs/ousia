use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use tauri::AppHandle;

use crate::storage::paths;

pub fn open_db(app: &AppHandle) -> Result<Connection> {
    let path = paths::db_path(app)?;
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    init_schema(&conn)?;
    Ok(conn)
}

pub(crate) fn init_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS schema_version (
          version INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS documents (
          id TEXT PRIMARY KEY,
          title TEXT NOT NULL,
          source_kind TEXT NOT NULL DEFAULT 'draft',
          draft_number INTEGER,
          current_assessment_run_id TEXT,
          current_analysis_snapshot_id TEXT,
          created_at TEXT NOT NULL,
          updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS draft_number_sequence (
          id INTEGER PRIMARY KEY CHECK (id = 1),
          next_number INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS bundled_documents (
          bundle_key TEXT PRIMARY KEY,
          document_id TEXT NOT NULL,
          installed_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS assessment_runs (
          id TEXT PRIMARY KEY,
          document_id TEXT NOT NULL,
          draft_hash TEXT NOT NULL,
          draft_markdown TEXT NOT NULL,
          assessment_json TEXT NOT NULL,
          raw_response TEXT NOT NULL,
          inference_provider TEXT NOT NULL,
          inference_model TEXT NOT NULL,
          generation_language TEXT NOT NULL DEFAULT 'en',
          created_at TEXT NOT NULL,
          FOREIGN KEY(document_id) REFERENCES documents(id) ON DELETE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_assessment_runs_document_created
          ON assessment_runs(document_id, created_at DESC);

        CREATE INDEX IF NOT EXISTS idx_assessment_runs_document_draft
          ON assessment_runs(document_id, draft_hash, created_at DESC);

        CREATE TABLE IF NOT EXISTS analysis_snapshots (
          id TEXT PRIMARY KEY,
          document_id TEXT NOT NULL,
          draft_hash TEXT NOT NULL,
          source_text TEXT NOT NULL,
          assessment_run_id TEXT NOT NULL,
          document_analysis_json TEXT NOT NULL,
          internal_analysis_json TEXT NOT NULL,
          inference_provider TEXT NOT NULL,
          inference_model TEXT NOT NULL,
          generation_language TEXT NOT NULL DEFAULT 'en',
          overview_revealed INTEGER NOT NULL DEFAULT 0,
          created_at TEXT NOT NULL,
          FOREIGN KEY(document_id) REFERENCES documents(id) ON DELETE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_analysis_snapshots_document_created
          ON analysis_snapshots(document_id, created_at DESC);

        CREATE INDEX IF NOT EXISTS idx_analysis_snapshots_document_draft
          ON analysis_snapshots(document_id, draft_hash, created_at DESC);

        CREATE TABLE IF NOT EXISTS feedback_items (
          id TEXT PRIMARY KEY,
          snapshot_id TEXT NOT NULL,
          scope TEXT NOT NULL,
          layer TEXT NOT NULL,
          document_kind TEXT,
          argument_kind TEXT,
          expression_kind TEXT,
          cause TEXT,
          finding TEXT NOT NULL,
          explanation TEXT NOT NULL,
          question TEXT,
          risk TEXT,
          verification_mode TEXT,
          rank INTEGER NOT NULL,
          status TEXT NOT NULL,
          anchor_json TEXT,
          dependency_json TEXT NOT NULL,
          argument_weight INTEGER NOT NULL,
          created_at TEXT NOT NULL,
          updated_at TEXT NOT NULL,
          FOREIGN KEY(snapshot_id) REFERENCES analysis_snapshots(id) ON DELETE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_feedback_items_snapshot_rank
          ON feedback_items(snapshot_id, rank ASC);

        "#,
    )?;

    crate::document::article::init_schema(conn)?;
    let previous_version = conn
        .query_row("SELECT version FROM schema_version LIMIT 1", [], |row| {
            row.get::<_, i64>(0)
        })
        .optional()?;

    if previous_version.is_some_and(|version| version < 20) {
        conn.execute_batch(
            "DROP TABLE IF EXISTS analysis_conversation_message_reveals;
             DROP TABLE IF EXISTS analysis_conversations;",
        )?;
    }
    create_analysis_conversation_tables(conn)?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS guided_sessions (
           document_id TEXT PRIMARY KEY REFERENCES documents(id) ON DELETE CASCADE,
           state_json TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS document_conversations (
           document_id TEXT PRIMARY KEY REFERENCES documents(id) ON DELETE CASCADE,
           state_json TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS guided_revision_journal (
           document_id TEXT PRIMARY KEY REFERENCES documents(id) ON DELETE CASCADE,
           operation_json TEXT NOT NULL
         );",
    )?;

    conn.execute_batch(
        "DROP TABLE IF EXISTS clarity_sessions;
         DROP TABLE IF EXISTS structural_sessions;
         DROP TABLE IF EXISTS assumption_sessions;",
    )?;
    ensure_column(
        conn,
        "assessment_runs",
        "generation_language",
        "TEXT NOT NULL DEFAULT 'en'",
    )?;
    ensure_column(
        conn,
        "analysis_snapshots",
        "generation_language",
        "TEXT NOT NULL DEFAULT 'en'",
    )?;
    ensure_column(
        conn,
        "analysis_snapshots",
        "overview_revealed",
        "INTEGER NOT NULL DEFAULT 0",
    )?;
    ensure_column(
        conn,
        "documents",
        "source_kind",
        "TEXT NOT NULL DEFAULT 'draft'",
    )?;
    ensure_column(conn, "documents", "draft_number", "INTEGER")?;
    create_idea_branch_tables(conn)?;
    ensure_column(
        conn,
        "ideas",
        "sidebar_position",
        "INTEGER NOT NULL DEFAULT 0",
    )?;
    ensure_column(
        conn,
        "document_branches",
        "sidebar_position",
        "INTEGER NOT NULL DEFAULT 0",
    )?;
    ensure_column(conn, "document_branches", "label", "TEXT")?;
    backfill_draft_numbers(conn)?;
    conn.execute_batch(
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_documents_draft_number
         ON documents(draft_number)
         WHERE source_kind = 'draft' AND draft_number IS NOT NULL;",
    )?;
    ensure_column(conn, "documents", "current_assessment_run_id", "TEXT")?;
    ensure_column(conn, "documents", "current_analysis_snapshot_id", "TEXT")?;
    backfill_root_branches(conn)?;
    if previous_version.is_none_or(|version| version < 29) {
        super::ordering::initialize(conn)?;
    }
    if previous_version.is_some_and(|version| version < 27) {
        synchronize_idea_titles(conn)?;
    }
    ensure_column(conn, "feedback_items", "document_kind", "TEXT")?;
    ensure_column(conn, "feedback_items", "argument_kind", "TEXT")?;
    ensure_column(conn, "feedback_items", "expression_kind", "TEXT")?;
    ensure_column(conn, "feedback_items", "question", "TEXT")?;
    conn.execute_batch("DROP TABLE IF EXISTS document_state;")?;

    if previous_version.is_some_and(|version| version < 15) {
        conn.execute_batch(
            "UPDATE documents
             SET current_assessment_run_id = NULL,
                 current_analysis_snapshot_id = NULL;
             DELETE FROM analysis_conversations;
             DELETE FROM feedback_items;
             DELETE FROM analysis_snapshots;
             DELETE FROM assessment_runs;",
        )?;
    }

    if previous_version.is_some_and(|version| version < 22) {
        conn.execute_batch(
            "UPDATE documents SET current_analysis_snapshot_id = NULL;
             DELETE FROM analysis_conversations;
             DELETE FROM feedback_items;
             DELETE FROM analysis_snapshots;",
        )?;
    }

    if previous_version.is_some_and(|version| version < 23) {
        conn.execute_batch(
            "UPDATE documents
             SET current_assessment_run_id = NULL,
                 current_analysis_snapshot_id = NULL;
             DELETE FROM analysis_conversations;
             DELETE FROM feedback_items;
             DELETE FROM analysis_snapshots;
             DELETE FROM assessment_runs;",
        )?;
    }

    let count: i64 = conn.query_row("SELECT COUNT(*) FROM schema_version", [], |row| row.get(0))?;
    if count == 0 {
        conn.execute("INSERT INTO schema_version (version) VALUES (29)", [])?;
    } else {
        conn.execute("UPDATE schema_version SET version = 29", [])?;
    }

    Ok(())
}

fn create_idea_branch_tables(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS ideas (
          id TEXT PRIMARY KEY,
          title TEXT NOT NULL,
          draft_number INTEGER NOT NULL UNIQUE,
          active_document_id TEXT NOT NULL,
          created_at TEXT NOT NULL,
          updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS document_branches (
          document_id TEXT PRIMARY KEY,
          idea_id TEXT NOT NULL,
          parent_document_id TEXT,
          branch_number INTEGER NOT NULL,
          label TEXT,
          working_mode TEXT NOT NULL DEFAULT 'feedback',
          created_at TEXT NOT NULL,
          FOREIGN KEY(document_id) REFERENCES documents(id) ON DELETE CASCADE,
          FOREIGN KEY(idea_id) REFERENCES ideas(id) ON DELETE CASCADE,
          FOREIGN KEY(parent_document_id) REFERENCES documents(id) ON DELETE RESTRICT,
          UNIQUE(idea_id, parent_document_id, branch_number)
        );

        CREATE INDEX IF NOT EXISTS idx_document_branches_idea
          ON document_branches(idea_id, branch_number);
        CREATE INDEX IF NOT EXISTS idx_document_branches_parent
          ON document_branches(parent_document_id);
        "#,
    )?;
    Ok(())
}

fn backfill_root_branches(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        r#"
        INSERT OR IGNORE INTO ideas (
          id, title, draft_number, active_document_id, created_at, updated_at
        )
        SELECT id, title, draft_number, id, created_at, updated_at
        FROM documents AS document
        WHERE source_kind = 'draft' AND draft_number IS NOT NULL
          AND NOT EXISTS (
            SELECT 1 FROM document_branches AS branch
            WHERE branch.document_id = document.id
          );

        INSERT OR IGNORE INTO document_branches (
          document_id, idea_id, parent_document_id, branch_number,
          working_mode, created_at
        )
        SELECT id, id, NULL, 0, 'feedback', created_at
        FROM documents AS document
        WHERE source_kind = 'draft' AND draft_number IS NOT NULL
          AND NOT EXISTS (
            SELECT 1 FROM document_branches AS branch
            WHERE branch.document_id = document.id
          );
        "#,
    )?;
    Ok(())
}

fn synchronize_idea_titles(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        r#"
        UPDATE documents
        SET title = (
          SELECT idea.title
          FROM document_branches AS branch
          JOIN ideas AS idea ON idea.id = branch.idea_id
          WHERE branch.document_id = documents.id
        )
        WHERE EXISTS (
          SELECT 1 FROM document_branches AS branch
          WHERE branch.document_id = documents.id
        );
        "#,
    )?;
    Ok(())
}

fn backfill_draft_numbers(conn: &Connection) -> Result<()> {
    let first_available: i64 = conn.query_row(
        "SELECT COALESCE(MAX(draft_number), 0) + 1 FROM documents",
        [],
        |row| row.get(0),
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO draft_number_sequence (id, next_number) VALUES (1, ?)",
        [first_available],
    )?;

    let mut next_number: i64 = conn.query_row(
        "SELECT next_number FROM draft_number_sequence WHERE id = 1",
        [],
        |row| row.get(0),
    )?;
    next_number = next_number.max(first_available);

    let document_ids = {
        let mut statement = conn.prepare(
            "SELECT document.id FROM documents AS document
             WHERE document.source_kind = 'draft' AND document.draft_number IS NULL
               AND NOT EXISTS (
                 SELECT 1 FROM document_branches AS branch
                 WHERE branch.document_id = document.id
               )
             ORDER BY document.created_at ASC, document.rowid ASC",
        )?;
        let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };

    for document_id in document_ids {
        conn.execute(
            "UPDATE documents SET draft_number = ? WHERE id = ?",
            params![next_number, document_id],
        )?;
        next_number += 1;
    }

    conn.execute(
        "UPDATE draft_number_sequence
         SET next_number = MAX(next_number, ?)
         WHERE id = 1",
        [next_number],
    )?;
    Ok(())
}

pub(crate) fn allocate_draft_number(conn: &Connection) -> Result<i64> {
    let next_number = conn.query_row(
        "UPDATE draft_number_sequence
         SET next_number = next_number + 1
         WHERE id = 1
         RETURNING next_number - 1",
        [],
        |row| row.get(0),
    )?;
    Ok(next_number)
}

fn create_analysis_conversation_tables(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS analysis_conversations (
          id TEXT PRIMARY KEY,
          document_id TEXT NOT NULL,
          snapshot_id TEXT NOT NULL,
          context_kind TEXT NOT NULL,
          context_key TEXT NOT NULL,
          state_json TEXT NOT NULL,
          created_at TEXT NOT NULL,
          updated_at TEXT NOT NULL,
          FOREIGN KEY(document_id) REFERENCES documents(id) ON DELETE CASCADE,
          FOREIGN KEY(snapshot_id) REFERENCES analysis_snapshots(id) ON DELETE CASCADE,
          UNIQUE(document_id, context_kind, context_key)
        );

        CREATE INDEX IF NOT EXISTS idx_analysis_conversations_document_updated
          ON analysis_conversations(document_id, updated_at DESC);

        CREATE INDEX IF NOT EXISTS idx_analysis_conversations_snapshot_context
          ON analysis_conversations(snapshot_id, context_kind, context_key);

        CREATE TABLE IF NOT EXISTS analysis_conversation_message_reveals (
          conversation_id TEXT NOT NULL,
          message_id TEXT NOT NULL,
          revealed_at TEXT NOT NULL,
          PRIMARY KEY(conversation_id, message_id),
          FOREIGN KEY(conversation_id) REFERENCES analysis_conversations(id) ON DELETE CASCADE
        );

        "#,
    )?;
    Ok(())
}

fn ensure_column(conn: &Connection, table: &str, column: &str, definition: &str) -> Result<()> {
    if column_exists(conn, table, column)? {
        return Ok(());
    }

    conn.execute(
        &format!("ALTER TABLE {table} ADD COLUMN {column} {definition}"),
        [],
    )?;
    Ok(())
}

fn column_exists(conn: &Connection, table: &str, column: &str) -> Result<bool> {
    let pragma = format!("PRAGMA table_info({table})");
    let mut statement = conn.prepare(&pragma)?;
    let rows = statement.query_map([], |row| row.get::<_, String>(1))?;

    for row in rows {
        if row? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table_exists(conn: &Connection, table: &str) -> Result<bool> {
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?",
            [table],
            |row| row.get(0),
        )?;
        Ok(count == 1)
    }

    #[test]
    fn initializes_document_schema_without_removed_integrations() -> Result<()> {
        let conn = Connection::open_in_memory()?;
        init_schema(&conn)?;
        init_schema(&conn)?;

        for table in ["documents", "analysis_snapshots", "article_sources"] {
            assert!(table_exists(&conn, table)?, "missing {table}");
        }
        for table in [
            "browser_sources",
            "notion_sources",
            "notion_source_blocks",
            "notion_feedback_comments",
        ] {
            assert!(!table_exists(&conn, table)?, "unexpected {table}");
        }
        Ok(())
    }

    #[test]
    fn resets_generated_assessment_and_analysis_without_losing_authored_state() -> Result<()> {
        let conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        init_schema(&conn)?;
        conn.execute_batch(
            r#"
            INSERT INTO documents (
              id, title, current_assessment_run_id, current_analysis_snapshot_id,
              created_at, updated_at
            ) VALUES (
              'document', 'Draft', 'assessment', 'snapshot', 'created', 'updated'
            );
            INSERT INTO assessment_runs (
              id, document_id, draft_hash, draft_markdown, assessment_json,
              raw_response, inference_provider, inference_model, created_at
            ) VALUES (
              'assessment', 'document', 'hash', 'draft', '{}', '{}',
              'openai', 'model', 'created'
            );
            CREATE TABLE assumption_sessions (
              id TEXT PRIMARY KEY,
              document_id TEXT NOT NULL,
              runtime_status TEXT NOT NULL,
              draft_hash TEXT NOT NULL,
              cause TEXT NOT NULL,
              assumption_id TEXT NOT NULL,
              state_json TEXT NOT NULL,
              created_at TEXT NOT NULL,
              updated_at TEXT NOT NULL
            );
            INSERT INTO assumption_sessions (
              id, document_id, runtime_status, draft_hash, cause, assumption_id,
              state_json, created_at, updated_at
            ) VALUES (
              'assumption', 'document', 'active', 'hash', 'why', 'a1',
              '{}', 'created', 'updated'
            );
            INSERT INTO analysis_snapshots (
              id, document_id, draft_hash, source_text, assessment_run_id,
              document_analysis_json, internal_analysis_json, inference_provider,
              inference_model, created_at
            ) VALUES (
              'snapshot', 'document', 'hash', 'draft', 'assessment', '{}', '{}',
              'openai', 'model', 'created'
            );
            INSERT INTO feedback_items (
              id, snapshot_id, scope, layer, finding, explanation, rank, status,
              dependency_json, argument_weight, created_at, updated_at
            ) VALUES (
              'feedback', 'snapshot', 'text', 'argument', 'Finding', 'Explanation',
              1, 'active', '{}', 1, 'created', 'updated'
            );
            INSERT INTO analysis_conversations (
              id, document_id, snapshot_id, context_kind, context_key, state_json,
              created_at, updated_at
            ) VALUES (
              'conversation', 'document', 'snapshot', 'feedback', 'feedback', '{}',
              'created', 'updated'
            );

            ALTER TABLE assumption_sessions ADD COLUMN codex_thread_id TEXT;
            UPDATE assumption_sessions SET codex_thread_id = 'legacy-binding';

            CREATE TABLE clarity_sessions (id TEXT PRIMARY KEY);
            CREATE TABLE structural_sessions (id TEXT PRIMARY KEY);
            INSERT INTO clarity_sessions VALUES ('clarity');
            INSERT INTO structural_sessions VALUES ('structural');
            UPDATE schema_version SET version = 7;
            "#,
        )?;

        init_schema(&conn)?;

        assert!(!table_exists(&conn, "clarity_sessions")?);
        assert!(!table_exists(&conn, "structural_sessions")?);
        assert!(!table_exists(&conn, "assumption_sessions")?);
        assert!(column_exists(&conn, "feedback_items", "document_kind")?);
        assert!(column_exists(&conn, "feedback_items", "argument_kind")?);
        assert!(column_exists(&conn, "feedback_items", "expression_kind")?);
        assert!(table_exists(
            &conn,
            "analysis_conversation_message_reveals"
        )?);

        let document_count: i64 =
            conn.query_row("SELECT COUNT(*) FROM documents", [], |row| row.get(0))?;
        assert_eq!(document_count, 1, "documents were not preserved");
        for table in [
            "analysis_snapshots",
            "feedback_items",
            "analysis_conversations",
            "assessment_runs",
        ] {
            let count: i64 =
                conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                    row.get(0)
                })?;
            assert_eq!(count, 0, "{table} was not reset");
        }

        let pointers: (Option<String>, Option<String>) = conn.query_row(
            "SELECT current_assessment_run_id, current_analysis_snapshot_id FROM documents WHERE id = 'document'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        assert_eq!(pointers, (None, None));

        let version: i64 =
            conn.query_row("SELECT version FROM schema_version", [], |row| row.get(0))?;
        assert_eq!(version, 29);
        Ok(())
    }

    #[test]
    fn discards_analysis_snapshots_from_before_expression_feedback() -> Result<()> {
        let conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        init_schema(&conn)?;
        conn.execute_batch(
            r#"
            INSERT INTO documents (id, title, created_at, updated_at)
            VALUES ('document', 'Draft', 'created', 'updated');
            INSERT INTO analysis_snapshots (
              id, document_id, draft_hash, source_text, assessment_run_id,
              document_analysis_json, internal_analysis_json, inference_provider,
              inference_model, created_at
            ) VALUES (
              'snapshot', 'document', 'hash', 'draft', 'assessment', '{}', '{}',
              'openai', 'model', 'created'
            );
            INSERT INTO analysis_conversations (
              id, document_id, snapshot_id, context_kind, context_key, state_json,
              created_at, updated_at
            ) VALUES (
              'conversation', 'document', 'snapshot', 'feedback', 'feedback', '{}',
              'created', 'updated'
            );
            UPDATE schema_version SET version = 19;
            "#,
        )?;

        init_schema(&conn)?;

        let snapshot_count: i64 =
            conn.query_row("SELECT COUNT(*) FROM analysis_snapshots", [], |row| {
                row.get(0)
            })?;
        let conversation_count: i64 =
            conn.query_row("SELECT COUNT(*) FROM analysis_conversations", [], |row| {
                row.get(0)
            })?;
        let version: i64 =
            conn.query_row("SELECT version FROM schema_version", [], |row| row.get(0))?;
        assert_eq!(snapshot_count, 0);
        assert_eq!(conversation_count, 0);
        assert_eq!(version, 29);
        Ok(())
    }

    #[test]
    fn backfills_drafts_and_keeps_the_sequence_monotonic() -> Result<()> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(
            r#"
            CREATE TABLE schema_version (version INTEGER NOT NULL);
            INSERT INTO schema_version VALUES (20);

            CREATE TABLE documents (
              id TEXT PRIMARY KEY,
              title TEXT NOT NULL,
              source_kind TEXT NOT NULL DEFAULT 'draft',
              current_assessment_run_id TEXT,
              current_analysis_snapshot_id TEXT,
              created_at TEXT NOT NULL,
              updated_at TEXT NOT NULL
            );
            INSERT INTO documents VALUES
              ('second', '', 'draft', NULL, NULL, '2026-02-01', '2026-02-01'),
              ('hidden', 'Page', 'external', NULL, NULL, '2026-01-15', '2026-01-15'),
              ('first', '', 'draft', NULL, NULL, '2026-01-01', '2026-01-01');
            "#,
        )?;

        init_schema(&conn)?;

        let first: i64 = conn.query_row(
            "SELECT draft_number FROM documents WHERE id = 'first'",
            [],
            |row| row.get(0),
        )?;
        let second: i64 = conn.query_row(
            "SELECT draft_number FROM documents WHERE id = 'second'",
            [],
            |row| row.get(0),
        )?;
        let hidden: Option<i64> = conn.query_row(
            "SELECT draft_number FROM documents WHERE id = 'hidden'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!((first, second, hidden), (1, 2, None));

        assert_eq!(allocate_draft_number(&conn)?, 3);
        assert_eq!(allocate_draft_number(&conn)?, 4);

        init_schema(&conn)?;
        assert_eq!(allocate_draft_number(&conn)?, 5);
        Ok(())
    }

    #[test]
    fn repeated_initialization_never_promotes_a_branch_to_an_idea() -> Result<()> {
        let conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        init_schema(&conn)?;
        conn.execute_batch(
            r#"
            INSERT INTO documents(
              id, title, source_kind, draft_number, created_at, updated_at
            ) VALUES
              ('root', 'Idea', 'draft', 1, 'created', 'created'),
              ('branch', 'Diverged title', 'draft', NULL, 'created', 'created');
            INSERT INTO ideas(
              id, title, draft_number, active_document_id, created_at, updated_at
            ) VALUES ('root', 'Idea', 1, 'branch', 'created', 'created');
            INSERT INTO document_branches(
              document_id, idea_id, parent_document_id, branch_number,
              working_mode, created_at
            ) VALUES
              ('root', 'root', NULL, 0, 'feedback', 'created'),
              ('branch', 'root', 'root', 1, 'feedback', 'created');
            UPDATE schema_version SET version = 26;
            "#,
        )?;

        init_schema(&conn)?;
        init_schema(&conn)?;

        let branch_number: Option<i64> = conn.query_row(
            "SELECT draft_number FROM documents WHERE id = 'branch'",
            [],
            |row| row.get(0),
        )?;
        let idea_count: i64 = conn.query_row("SELECT COUNT(*) FROM ideas", [], |row| row.get(0))?;
        let branch_title: String = conn.query_row(
            "SELECT title FROM documents WHERE id = 'branch'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(branch_number, None);
        assert_eq!(idea_count, 1);
        assert_eq!(branch_title, "Idea");
        assert!(column_exists(&conn, "document_branches", "label")?);
        Ok(())
    }
}
