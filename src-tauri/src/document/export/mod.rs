mod docx;
mod pdf;

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use rusqlite::OptionalExtension;
use serde::Deserialize;
use tauri::AppHandle;
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;
use uuid::Uuid;

use crate::document;
use crate::storage::db;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    Pdf,
    Docx,
    Markdown,
}

impl ExportFormat {
    fn extension(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Docx => "docx",
            Self::Markdown => "md",
        }
    }

    fn filter_name(self) -> &'static str {
        match self {
            Self::Pdf => "PDF document",
            Self::Docx => "Word document",
            Self::Markdown => "Markdown document",
        }
    }
}

#[derive(Debug, Clone)]
struct ExportDocument {
    title: String,
    draft_number: i64,
    body: String,
}

impl ExportDocument {
    fn load(app: &AppHandle, document_id: &str) -> Result<Self> {
        let connection = db::open_db(app)?;
        let metadata = connection
            .query_row(
                r#"
                SELECT title, draft_number
                FROM documents
                WHERE id = ? AND source_kind = 'draft'
                "#,
                [document_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<i64>>(1)?)),
            )
            .optional()?;
        let Some((title, draft_number)) = metadata else {
            bail!("The document is no longer available for export.");
        };
        let draft_number = draft_number.context("The document has no document number.")?;
        let body = document::load_draft(app, document_id)?;

        Ok(Self {
            title,
            draft_number,
            body,
        })
    }

    fn paragraphs(&self) -> Vec<String> {
        let normalized = self.body.replace("\r\n", "\n").replace('\r', "\n");
        normalized
            .split("\n\n")
            .filter_map(|block| {
                let paragraph = block
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
                (!paragraph.is_empty()).then_some(paragraph)
            })
            .collect()
    }

    fn markdown(&self) -> String {
        if self.title.trim().is_empty() {
            return self.body.clone();
        }
        if self.body.is_empty() {
            return format!("# {}\n", self.title.trim());
        }
        format!("# {}\n\n{}", self.title.trim(), self.body)
    }

    fn default_filename(&self, format: ExportFormat) -> String {
        let fallback = format!("Document {}", self.draft_number);
        format!(
            "{}.{}",
            sanitize_filename(&self.title, &fallback),
            format.extension()
        )
    }

    fn render(&self, format: ExportFormat) -> Result<Vec<u8>> {
        match format {
            ExportFormat::Pdf => pdf::render(self),
            ExportFormat::Docx => docx::render(self),
            ExportFormat::Markdown => Ok(self.markdown().into_bytes()),
        }
    }
}

pub fn copy_document_as_markdown(app: &AppHandle, document_id: &str) -> Result<()> {
    let markdown = ExportDocument::load(app, document_id)?.markdown();
    app.clipboard()
        .write_text(markdown)
        .context("Could not copy the document as Markdown.")
}

pub fn export_document(app: &AppHandle, document_id: &str, format: ExportFormat) -> Result<bool> {
    let document = ExportDocument::load(app, document_id)?;
    let selection = app
        .dialog()
        .file()
        .set_title("Export document")
        .set_file_name(document.default_filename(format))
        .add_filter(format.filter_name(), &[format.extension()])
        .blocking_save_file();
    let Some(selection) = selection else {
        return Ok(false);
    };

    let destination = ensure_extension(
        selection
            .into_path()
            .context("The selected export destination is not a file path.")?,
        format.extension(),
    );
    let bytes = document.render(format)?;
    write_atomically(&destination, &bytes)?;
    Ok(true)
}

fn sanitize_filename(title: &str, fallback: &str) -> String {
    let replaced = title
        .trim()
        .chars()
        .map(|character| {
            if character.is_control()
                || matches!(
                    character,
                    '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'
                )
            {
                ' '
            } else {
                character
            }
        })
        .collect::<String>();
    let collapsed = replaced.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut sanitized = collapsed
        .trim_matches(|character| character == '.' || character == ' ')
        .chars()
        .take(120)
        .collect::<String>();

    if sanitized.is_empty() || is_windows_reserved_name(&sanitized) {
        sanitized = fallback.to_string();
    }
    sanitized
}

fn is_windows_reserved_name(filename: &str) -> bool {
    let stem = filename
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches(['.', ' '])
        .to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && matches!(stem.as_bytes()[3], b'1'..=b'9'))
}

fn ensure_extension(path: PathBuf, extension: &str) -> PathBuf {
    if path
        .extension()
        .and_then(|current| current.to_str())
        .is_some_and(|current| current.eq_ignore_ascii_case(extension))
    {
        path
    } else {
        path.with_extension(extension)
    }
}

fn write_atomically(destination: &Path, bytes: &[u8]) -> Result<()> {
    let parent = destination
        .parent()
        .context("The export destination has no parent directory.")?;
    let file_name = destination
        .file_name()
        .and_then(|name| name.to_str())
        .context("The export destination has an invalid file name.")?;
    let temporary = parent.join(format!(".{file_name}.{}.tmp", Uuid::new_v4().simple()));

    let result = (|| -> Result<()> {
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary)
            .with_context(|| format!("Could not create {}.", temporary.display()))?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);

        replace_destination(&temporary, destination)?;
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(not(target_os = "windows"))]
fn replace_destination(temporary: &Path, destination: &Path) -> Result<()> {
    fs::rename(temporary, destination).with_context(|| {
        format!(
            "Could not replace the export destination {}.",
            destination.display()
        )
    })
}

#[cfg(target_os = "windows")]
fn replace_destination(temporary: &Path, destination: &Path) -> Result<()> {
    if destination.exists() {
        fs::remove_file(destination).with_context(|| {
            format!(
                "Could not replace the export destination {}.",
                destination.display()
            )
        })?;
    }
    fs::rename(temporary, destination)
        .with_context(|| format!("Could not move the export into {}.", destination.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(title: &str, body: &str) -> ExportDocument {
        ExportDocument {
            title: title.to_string(),
            draft_number: 7,
            body: body.to_string(),
        }
    }

    #[test]
    fn sanitizes_export_filenames_without_losing_unicode() {
        assert_eq!(
            document("  Étude: lumière / forme?  ", "").default_filename(ExportFormat::Pdf),
            "Étude lumière forme.pdf"
        );
        assert_eq!(
            document("CON", "").default_filename(ExportFormat::Docx),
            "Document 7.docx"
        );
    }

    #[test]
    fn empty_title_uses_the_document_number() {
        assert_eq!(
            document("", "Body").default_filename(ExportFormat::Markdown),
            "Document 7.md"
        );
    }

    #[test]
    fn markdown_keeps_the_saved_body_and_adds_only_an_authored_title() {
        assert_eq!(
            document("A title", "First.\n\nSecond.\n").markdown(),
            "# A title\n\nFirst.\n\nSecond.\n"
        );
        assert_eq!(
            document("", "First.\n\nSecond.").markdown(),
            "First.\n\nSecond."
        );
    }

    #[test]
    fn paragraphs_keep_order_and_unicode() {
        assert_eq!(
            document("", "Première ligne.\nSuite.\n\nZweiter Absatz.").paragraphs(),
            vec!["Première ligne. Suite.", "Zweiter Absatz."]
        );
    }

    #[test]
    fn replaces_an_incorrect_extension() {
        assert_eq!(
            ensure_extension(PathBuf::from("draft.txt"), "pdf"),
            PathBuf::from("draft.pdf")
        );
        assert_eq!(
            ensure_extension(PathBuf::from("draft.PDF"), "pdf"),
            PathBuf::from("draft.PDF")
        );
    }
}
