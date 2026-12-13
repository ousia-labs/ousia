# Packaged workspace probe

## What

A hidden native test of the main window's startup commands.

## Why

The development server and the packaged app can report different root paths.
Only the packaged protocol exercises the URL seen by the release build.

## How

Use the configured main window in private mode. Substitute synthetic HTML
for the bundled page, run the production caller check, and require a document
response before the settings call. No database or inference runtime is opened.

After building the frontend, run `cargo run --manifest-path src-tauri/Cargo.toml
--locked --release --features app-store,tauri/custom-protocol --example
packaged_workspace_probe` with the desktop V8 mirror.
