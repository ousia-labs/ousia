pub mod context;
pub mod edits;
pub mod execution;
pub mod instructions;
pub mod proposals;
pub mod publication;
mod types;

pub use crate::document::GuidedDocument;
pub use types::*;

pub fn timestamp() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

#[cfg(test)]
mod revision_tests;
#[cfg(test)]
mod subtitle_tests;
#[cfg(test)]
mod list_tests;
#[cfg(test)]
mod tests;
