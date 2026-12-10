# Shared Inference Boundary

## What

Portable turn types, cancellation, and Codex execution.

## Why

The backend must remain independent of Tauri and application storage.

## How

Exports the shared backend and a callback-based event recorder. The desktop app installs a Tokio runtime with 8 MiB worker stacks before app-server startup. Codex owns account storage and refresh.
