use std::path::PathBuf;

use anyhow::{Context, Result};
use tauri::{AppHandle, Manager};

const DB_NAME: &str = "ousia-v2.sqlite3";

pub fn app_dir(app: &AppHandle) -> Result<PathBuf> {
    let dir = app
        .path()
        .app_data_dir()
        .context("failed to resolve app data directory")?;
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn documents_dir(app: &AppHandle) -> Result<PathBuf> {
    let dir = app_dir(app)?.join("documents");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn db_path(app: &AppHandle) -> Result<PathBuf> {
    Ok(app_dir(app)?.join(DB_NAME))
}

pub fn draft_path(app: &AppHandle, document_id: &str) -> Result<PathBuf> {
    Ok(document_dir(app, document_id)?.join("draft.md"))
}

pub fn document_dir(app: &AppHandle, document_id: &str) -> Result<PathBuf> {
    let dir = documents_dir(app)?.join(document_id);
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

pub fn draft_hash(content: &str) -> String {
    ousia_app_core::document::content_hash(content)
}
