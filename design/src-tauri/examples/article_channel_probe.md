# Article Channel Isolation Probe

## What

Hidden native regression for cross-webview IPC response theft.

## Why

Capability denial alone did not protect the old runtime's internal channel queue.

## How

Queues a large synthetic response for a trusted local view and pauses its fetch.
Gives the exact pending ID to a different-origin website view, verifies its fetch
is denied, then lets the owner retrieve the complete payload. Uses the real Tauri
transport and capture capability with native caller checks; no account, document
database, screenshots, or visual QA. Run `cargo run --manifest-path
src-tauri/Cargo.toml --example article_channel_probe` with a debug build.
