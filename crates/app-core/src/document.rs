use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

/// Identity of the exact document body, independent of its title or edit revision.
pub fn content_hash(content: &str) -> String {
    format!("{:x}", Sha1::digest(content.as_bytes()))
}

pub fn revision(title: &str, content: &str) -> String {
    format!(
        "{:x}",
        Sha1::digest(serde_json::to_vec(&(title, content)).unwrap())
    )
}
pub fn validate_title(title: &str) -> Result<String> {
    let title = title.trim();
    ensure!(
        title.chars().count() <= 80,
        "Document title must contain at most 80 characters"
    );
    Ok(title.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuidedDocument {
    pub title: String,
    pub content: String,
    pub revision: String,
}

impl GuidedDocument {
    pub fn new(title: String, content: String) -> Self {
        let revision = revision(&title, &content);
        Self {
            title,
            content,
            revision,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ParagraphReferenceTarget {
    pub paragraph_id: String,
    pub paragraph_index: usize,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ParagraphReference {
    pub id: String,
    pub document_revision: String,
    pub targets: Vec<ParagraphReferenceTarget>,
}
