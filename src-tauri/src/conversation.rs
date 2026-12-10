//! Desktop persistence adapter for the shared analysis-cycle conversation.
use anyhow::{ensure, Context, Result};
use ousia_app_core::conversation::Cycle;
use rusqlite::{params, Connection, OptionalExtension};

pub fn read(conn: &Connection, document_id: &str) -> Result<Option<Cycle>> {
    let json: Option<String> = conn
        .query_row(
            "SELECT state_json FROM document_conversations WHERE document_id = ?",
            [document_id],
            |row| row.get(0),
        )
        .optional()?;
    json.map(|json| {
        serde_json::from_str(&json)
            .context("Saved conversation cycle is incompatible; run a new analysis.")
    })
    .transpose()
}

pub fn load(conn: &Connection, document_id: &str, snapshot_id: &str) -> Result<Cycle> {
    let cycle = read(conn, document_id)?
        .context("Run a new analysis to initialize the shared conversation.")?;
    ensure!(
        cycle.document_id == document_id && cycle.snapshot_id == snapshot_id,
        "guided.analysisChanged"
    );
    Ok(cycle)
}

pub fn write(conn: &Connection, cycle: &Cycle) -> Result<()> {
    conn.execute(
        "INSERT INTO document_conversations(document_id, state_json) VALUES (?, ?)
        ON CONFLICT(document_id) DO UPDATE SET state_json = excluded.state_json",
        params![cycle.document_id, serde_json::to_string(cycle)?],
    )?;
    Ok(())
}

pub fn begin(conn: &Connection, document_id: &str, snapshot_id: &str) -> Result<Cycle> {
    let mut cycle =
        read(conn, document_id)?.unwrap_or_else(|| Cycle::new(document_id, snapshot_id));
    cycle.begin(snapshot_id);
    write(conn, &cycle)?;
    Ok(cycle)
}

/// Explicit branch copies receive new focus/message identities and no provider binding.
pub fn fork(
    conn: &Connection,
    source: &str,
    target: &str,
    snapshot: &str,
    focuses: &std::collections::HashMap<String, ousia_app_core::conversation::Focus>,
    messages: &std::collections::HashMap<String, String>,
) -> Result<()> {
    let mut cycle = Cycle::new(target, snapshot);
    if let Some(original) = read(conn, source)? {
        for mut message in original.messages {
            let Some(id) = messages.get(&message.id) else {
                continue;
            };
            let focus = focuses
                .get(&message.focus.id)
                .context("Missing branch conversation focus.")?;
            message.id = id.clone();
            message.focus = focus.clone();
            if let Ok(mut envelope) = serde_json::from_str::<serde_json::Value>(&message.content) {
                if let Some(context) = envelope.get_mut("applicationContext") {
                    context["documentId"] = target.into();
                    context["snapshotId"] = snapshot.into();
                    context["focus"] = serde_json::to_value(focus)?;
                } else if envelope.get("focus").is_some() {
                    envelope["focus"] = serde_json::to_value(focus)?;
                    envelope["snapshotId"] = snapshot.into();
                }
                message.content = envelope.to_string();
            }
            cycle.messages.push(message);
        }
    }
    write(conn, &cycle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ousia_app_core::conversation::{Focus, ThreadBinding};
    #[test]
    fn cycles_are_persisted_per_document_and_reset_without_deleting_ui_history() -> Result<()> {
        let conn = Connection::open_in_memory()?;
        crate::storage::db::init_schema(&conn)?;
        for id in ["a", "b"] {
            conn.execute(
                "INSERT INTO documents(id,title,source_kind,created_at,updated_at)
            VALUES (?,'Idea','draft','now','now')",
                [id],
            )?;
        }
        let mut cycle = begin(&conn, "a", "first")?;
        cycle.opening(Focus::guided("guided"), "opening", "Question")?;
        cycle.binding = Some(ThreadBinding {
            snapshot_id: "first".into(),
            thread_id: "provider".into(),
            last_message_id: "opening".into(),
        });
        write(&conn, &cycle)?;
        assert_eq!(load(&conn, "a", "first")?, cycle);
        assert!(read(&conn, "b")?.is_none());
        let next = begin(&conn, "a", "second")?;
        assert!(next.messages.is_empty());
        assert_eq!(next.binding.unwrap().thread_id, "provider");
        assert!(load(&conn, "a", "first").is_err());
        conn.execute("DELETE FROM documents WHERE id='a'", [])?;
        assert!(read(&conn, "a")?.is_none());
        Ok(())
    }
}
