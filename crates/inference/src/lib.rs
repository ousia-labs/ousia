//! Contained Codex inference for Ousia's desktop application.
mod cancellation;
pub mod codex;
mod json_schema;
mod recording;
mod types;

pub use cancellation::{Cancellation, Cancelled};
pub use types::*;

/// Codex's debug RPC dispatcher requires more than Tokio's default worker stack.
/// Install this runtime before creating the app-server.
pub fn async_runtime() -> std::io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_stack_size(8 * 1024 * 1024)
        .build()
}

pub type EventRecorder = std::sync::Arc<dyn Fn(&str, serde_json::Value) + Send + Sync>;

mod paths {
    pub fn now_iso() -> String {
        chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
    }
}
