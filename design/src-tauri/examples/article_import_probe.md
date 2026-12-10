# Native Import Security Probe

## What

Hidden native WebKit/WebView2 capture and IPC-denial check.

## Why

Mocked DOM tests cannot establish a real Tauri security boundary.

## How

Runs a synthetic loopback page with the production command policy and capture
script. Asserts workspace, inference, capture-start, and plugin access is denied
to the website, while JavaScript-rendered text reaches
native code. Workspace denial exercises the current document-revision command.
Uses no live website, user database, account, or screenshots.
Run with `cargo run --manifest-path src-tauri/Cargo.toml --example article_import_probe`.
