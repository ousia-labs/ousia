//! Ordinary drafts with optional article provenance, not hidden browser selections.
use crate::storage::{db, paths};
use anyhow::{ensure, Result};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use std::{fs, path::Path};

pub fn init_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS article_sources (
        document_id TEXT PRIMARY KEY REFERENCES documents(id) ON DELETE CASCADE,
        url TEXT NOT NULL, original_title TEXT NOT NULL, imported_at TEXT NOT NULL,
        imported_body_hash TEXT NOT NULL
    );",
    )?;
    Ok(())
}

pub fn save(
    app: &tauri::AppHandle,
    id: &str,
    title: &str,
    url: &str,
    original_title: &str,
    body: &str,
) -> Result<()> {
    super::branch_management::with_tree_lock(|| {
        save_with_connection(
            &mut db::open_db(app)?,
            &paths::documents_dir(app)?,
            id,
            title,
            url,
            original_title,
            body,
        )
    })
}

fn save_with_connection(
    conn: &mut Connection,
    documents: &Path,
    id: &str,
    title: &str,
    url: &str,
    original_title: &str,
    body: &str,
) -> Result<()> {
    uuid::Uuid::parse_str(id)?;
    let title = super::validated_document_title(title)?;
    let url = crate::article_import::security::web_url(url).map_err(anyhow::Error::msg)?;
    ensure!(
        !body.trim().is_empty() && body.len() <= 2_000_000,
        "Invalid imported document"
    );
    let hash = ousia_app_core::document::content_hash(body);
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let previous: Option<(String, String)> = tx
        .query_row(
            "SELECT url, imported_body_hash FROM article_sources WHERE document_id = ?",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    if let Some(previous) = previous {
        ensure!(
            previous == (url.to_string(), hash),
            "Conflicting import confirmation"
        );
        return Ok(());
    }
    let directory = documents.join(id);
    fs::create_dir_all(documents)?;
    // A collision must never replace an existing draft or unrelated directory.
    fs::create_dir(&directory)?;
    let result = (|| -> Result<()> {
        fs::write(directory.join("draft.pending"), body)?;
        fs::rename(directory.join("draft.pending"), directory.join("draft.md"))?;
        let now = paths::now_iso();
        let number = db::allocate_draft_number(&tx)?;
        tx.execute(
            "INSERT INTO documents(id,title,source_kind,draft_number,created_at,updated_at)
            VALUES (?,?,'draft',?,?,?)",
            params![id, title, number, now, now],
        )?;
        super::branches::register_root(&tx, id, &title, number, &now)?;
        tx.execute("INSERT INTO article_sources(document_id,url,original_title,imported_at,imported_body_hash)
            VALUES (?,?,?,?,?)", params![id,url.as_str(),original_title,now,hash])?;
        tx.commit()?;
        Ok(())
    })();
    if result.is_err() {
        // Only the two files in the new, validated UUID directory we just created.
        for name in ["draft.pending", "draft.md"] {
            let _ = fs::remove_file(directory.join(name));
        }
        let _ = fs::remove_dir(&directory);
    }
    result
}

pub fn clone_source(tx: &Transaction<'_>, source: &str, branch: &str) -> Result<()> {
    tx.execute("INSERT INTO article_sources(document_id,url,original_title,imported_at,imported_body_hash)
        SELECT ?,url,original_title,imported_at,imported_body_hash FROM article_sources WHERE document_id = ?",
        params![branch,source])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Connection, std::path::PathBuf) {
        let c = Connection::open_in_memory().unwrap();
        c.pragma_update(None, "foreign_keys", "ON").unwrap();
        db::init_schema(&c).unwrap();
        let dir = std::env::temp_dir().join(format!("ousia-article-{}", uuid::Uuid::new_v4()));
        (c, dir)
    }
    #[test]
    fn confirmation_registers_root_and_is_idempotent_without_overwriting_edits() {
        let (mut c, dir) = fixture();
        let id = uuid::Uuid::new_v4().to_string();
        let body = "## Section\n\nA **bold** claim.\n\n- One\n- Two";
        save_with_connection(
            &mut c,
            &dir,
            &id,
            "Title",
            "https://example.org/essay",
            "Original",
            body,
        )
        .unwrap();
        assert_eq!(
            super::super::branches::list_from_connection(&c)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            fs::read_to_string(dir.join(&id).join("draft.md")).unwrap(),
            body
        );
        fs::write(dir.join(&id).join("draft.md"), "Edited").unwrap();
        save_with_connection(
            &mut c,
            &dir,
            &id,
            "Title",
            "https://example.org/essay",
            "Original",
            body,
        )
        .unwrap();
        assert_eq!(
            fs::read_to_string(dir.join(&id).join("draft.md")).unwrap(),
            "Edited"
        );
        assert!(save_with_connection(
            &mut c,
            &dir,
            &id,
            "Title",
            "https://example.org/different",
            "Original",
            body
        )
        .is_err());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn provenance_clones_and_cascades_without_reimporting() {
        let (mut c, dir) = fixture();
        let id = uuid::Uuid::new_v4().to_string();
        save_with_connection(
            &mut c,
            &dir,
            &id,
            "Title",
            "https://example.org",
            "Original",
            "Text",
        )
        .unwrap();
        let tx = c.transaction().unwrap();
        tx.execute("INSERT INTO documents(id,title,source_kind,created_at,updated_at) VALUES ('branch','Title','draft','now','now')",[]).unwrap();
        clone_source(&tx, &id, "branch").unwrap();
        tx.commit().unwrap();
        assert_eq!(
            c.query_row("SELECT COUNT(*) FROM article_sources", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            2
        );
        c.execute("DELETE FROM documents WHERE id = 'branch'", [])
            .unwrap();
        assert_eq!(
            c.query_row("SELECT COUNT(*) FROM article_sources", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn failed_publication_cleans_new_files_and_never_overwrites_existing_directory() {
        let (mut c, dir) = fixture();
        let id = uuid::Uuid::new_v4().to_string();
        c.execute_batch("CREATE TRIGGER fail_import BEFORE INSERT ON article_sources BEGIN SELECT RAISE(ABORT,'fixture'); END;").unwrap();
        assert!(save_with_connection(
            &mut c,
            &dir,
            &id,
            "Title",
            "https://example.org",
            "Original",
            "Text"
        )
        .is_err());
        assert!(!dir.join(&id).exists());
        assert_eq!(
            c.query_row("SELECT COUNT(*) FROM documents", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );
        fs::create_dir(dir.join(&id)).unwrap();
        fs::write(dir.join(&id).join("draft.md"), "Keep").unwrap();
        assert!(save_with_connection(
            &mut c,
            &dir,
            &id,
            "Title",
            "https://example.org",
            "Original",
            "Text"
        )
        .is_err());
        assert_eq!(
            fs::read_to_string(dir.join(&id).join("draft.md")).unwrap(),
            "Keep"
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reopening_keeps_source_identity_and_normal_versioned_conversation_context() {
        use ousia_app_core::{
            conversation::{
                context::{prepare, TurnContext},
                AnalysisCheckpoint, Cycle, Focus,
            },
            document::GuidedDocument,
        };
        use ousia_inference::AppLanguage;
        use serde_json::{json, Value};
        let directory =
            std::env::temp_dir().join(format!("ousia-article-reopen-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&directory).unwrap();
        let database = directory.join("fixture.sqlite3");
        let documents = directory.join("documents");
        let id = uuid::Uuid::new_v4().to_string();
        let body = "## Café\n\nA **bold** argument.\n\n- First premise\n- Second premise";
        {
            let mut c = Connection::open(&database).unwrap();
            db::init_schema(&c).unwrap();
            save_with_connection(
                &mut c,
                &documents,
                &id,
                "Essay",
                "https://example.org/essay",
                "Original",
                body,
            )
            .unwrap();
        }
        let c = Connection::open(&database).unwrap();
        db::init_schema(&c).unwrap();
        assert_eq!(
            super::super::branches::list_from_connection(&c).unwrap()[0].id,
            id
        );
        let saved = fs::read_to_string(documents.join(&id).join("draft.md")).unwrap();
        assert_eq!(saved, body);
        assert_eq!(
            c.query_row(
                "SELECT imported_body_hash FROM article_sources WHERE document_id=?",
                [&id],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
            ousia_app_core::document::content_hash(body)
        );
        let checkpoint = AnalysisCheckpoint {
            snapshot_id: "analysis".into(),
            source_text: saved,
            document_analysis: json!({}),
            overview: None,
            findings: vec![],
            evidence: json!({}),
        };
        let cycle = Cycle::new(&id, "analysis");
        for text in [body.to_string(), format!("{body}\n\nA later edit.")] {
            let doc = GuidedDocument::new("Essay".into(), text.clone());
            let turn = prepare(
                TurnContext {
                    cycle: &cycle,
                    document: &doc,
                    checkpoint: &checkpoint,
                    focus: Focus::guided("guided"),
                    proposal_outcomes: json!([]),
                    language: AppLanguage::En,
                },
                "request",
                "Explain the argument",
            )
            .unwrap();
            let input: Value = serde_json::from_str(&turn.request.user_message).unwrap();
            assert_eq!(
                input["applicationContext"]["currentDocument"]["textSource"],
                if text == body {
                    "analysisCheckpoint"
                } else {
                    "currentDocument"
                }
            );
            assert!(turn.request.instructions.contains("Café"));
            let reply = r#"{"message":"See [the subtitle](ousia-ref:r1).","references":[{"id":"r1","paragraphIds":["p1"]}],"edits":[],"moves":[]}"#;
            let (_, _, references) =
                ousia_app_core::guided::edits::parse_reply(reply, &doc).unwrap();
            assert_eq!(references[0].targets[0].text, "## Café");
        }
        drop(c);
        fs::remove_dir_all(directory).unwrap();
    }
}
