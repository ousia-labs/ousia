use super::*;

fn conversation() -> GuidedConversation {
    GuidedConversation {
        id: "guided".into(),
        document_id: "doc".into(),
        snapshot_id: "epoch".into(),
        messages: vec![],
        proposals: vec![],
        revealed_message_ids: vec![],
    }
}

fn paragraph_reference() -> ParagraphReference {
    ParagraphReference {
        id: "r1".into(),
        document_revision: "revision".into(),
        targets: vec![crate::document::types::ParagraphReferenceTarget {
            paragraph_id: "p2".into(),
            paragraph_index: 1,
            text: "Une autre idée.".into(),
        }],
    }
}

#[test]
fn prepared_openings_are_idempotent_and_start_a_new_visible_epoch() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    db::init_schema(&conn)?;
    conn.execute(
        "INSERT INTO documents(id,title,source_kind,created_at,updated_at) VALUES ('doc','Idea','draft','now','now')",
        [],
    )?;
    let provenance = InferenceProvenance {
        provider: ousia_inference::InferenceProviderId::OpenAi,
        model: "test-model".into(),
    };

    store_prepared_opening(
        &conn,
        "doc",
        "epoch-one",
        "What should the trial establish?",
        &provenance,
        AppLanguage::De,
        "first",
    )?;
    store_prepared_opening(
        &conn,
        "doc",
        "epoch-one",
        "What should the trial establish?",
        &provenance,
        AppLanguage::De,
        "first",
    )?;
    store_prepared_opening(
        &conn,
        "doc",
        "epoch-two",
        "Which constraint matters now?",
        &provenance,
        AppLanguage::Fr,
        "second",
    )?;

    let state = storage::read(&conn, "doc")?.unwrap();
    assert_eq!(state.snapshot_id, "epoch-two");
    assert_eq!(state.messages.len(), 2);
    assert_eq!(state.messages[0].id, "opening:epoch-one");
    assert_eq!(state.messages[1].id, "opening:epoch-two");
    assert_eq!(state.messages[1].language, Some(AppLanguage::Fr));
    assert_eq!(state.messages[1].provenance.as_ref(), Some(&provenance));
    let cycle = conversation::load(&conn, "doc", "epoch-two")?;
    assert_eq!(cycle.messages.len(), 1);
    assert!(cycle.messages[0]
        .content
        .contains("Which constraint matters now?"));
    Ok(())
}

#[test]
fn paragraph_references_survive_guided_persistence() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    db::init_schema(&conn)?;
    conn.execute(
        "INSERT INTO documents(id,title,source_kind,created_at,updated_at) VALUES ('doc','Idea','draft','now','now')",
        [],
    )?;
    let mut state = conversation();
    state.messages.push(GuidedMessage {
        id: "reply".into(),
        role: "assistant".into(),
        text: "See [p2](ousia-ref:r1).".into(),
        references: vec![paragraph_reference()],
        snapshot_id: "epoch".into(),
        origin: "conversation_turn".into(),
        timestamp: "now".into(),
        provenance: None,
        language: None,
    });

    storage::write(&conn, &state)?;
    let restored = storage::read(&conn, "doc")?.unwrap();

    assert_eq!(restored.messages[0].references, vec![paragraph_reference()]);
    Ok(())
}

#[test]
fn journal_recovers_file_and_sqlite_before_or_after_file_replacement() -> Result<()> {
    for file_already_replaced in [false, true] {
        let mut conn = Connection::open_in_memory()?;
        db::init_schema(&conn)?;
        conn.execute("INSERT INTO documents(id,title,source_kind,created_at,updated_at) VALUES ('doc','Before','draft','now','now')", [])?;
        let before = GuidedDocument::new("Before".into(), "Old text".into());
        let after = GuidedDocument::new("After".into(), "New text".into());
        let operation = storage::Operation {
            before: before.clone(),
            after: after.clone(),
            conversation: conversation(),
        };
        conn.execute(
            "INSERT INTO guided_revision_journal VALUES ('doc',?)",
            [serde_json::to_string(&operation)?],
        )?;
        let path = std::env::temp_dir().join(format!("ousia-guided-{}", Uuid::new_v4()));
        std::fs::write(
            &path,
            if file_already_replaced {
                &after.content
            } else {
                &before.content
            },
        )?;
        storage::finish_operation(&mut conn, &path, "doc", &operation)?;
        assert_eq!(std::fs::read_to_string(&path)?, after.content);
        assert_eq!(
            conn.query_row("SELECT title FROM documents WHERE id='doc'", [], |row| {
                row.get::<_, String>(0)
            })?,
            after.title
        );
        assert_eq!(
            conn.query_row("SELECT count(*) FROM guided_revision_journal", [], |row| {
                row.get::<_, i64>(0)
            })?,
            0
        );
        assert!(storage::read(&conn, "doc")?.is_some());
        storage::finish_operation(&mut conn, &path, "doc", &operation)?;
        conn.execute("DELETE FROM documents WHERE id='doc'", [])?;
        assert!(storage::read(&conn, "doc")?.is_none());
        std::fs::remove_file(path)?;
    }
    Ok(())
}

#[test]
fn recovery_never_overwrites_unrelated_later_text() -> Result<()> {
    let mut conn = Connection::open_in_memory()?;
    db::init_schema(&conn)?;
    conn.execute("INSERT INTO documents(id,title,source_kind,created_at,updated_at) VALUES ('doc','Before','draft','now','now')", [])?;
    let operation = storage::Operation {
        before: GuidedDocument::new("Before".into(), "Old".into()),
        after: GuidedDocument::new("After".into(), "New".into()),
        conversation: conversation(),
    };
    let path = std::env::temp_dir().join(format!("ousia-guided-{}", Uuid::new_v4()));
    std::fs::write(&path, "Later manual work")?;
    assert!(storage::finish_operation(&mut conn, &path, "doc", &operation).is_err());
    assert_eq!(std::fs::read_to_string(&path)?, "Later manual work");
    std::fs::remove_file(path)?;
    Ok(())
}
