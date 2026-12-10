# Desktop Entry Point

## What

Starts the desktop application on the shared asynchronous runtime.

## Why

Codex's embedded dispatcher requires sufficient worker stack space.

## How

Retains Codex arg0 dispatch, installs ousia-inference's 8 MiB-worker Tokio runtime in Tauri, then invokes ousia_lib::run().
