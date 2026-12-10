# Desktop Inference

## What

Desktop facade over the shared Codex backend.

## Why

Keep Tauri settings and recording separate from the inference implementation.

## How

Re-exports shared turns, cancellation, provenance and account state. The service adds desktop settings and recording integration; app-core owns conversation context. There is no provider selector or local runtime.
