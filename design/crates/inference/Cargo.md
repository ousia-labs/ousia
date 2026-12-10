# Shared Inference Package

## What

One Rust package for the contained Codex backend used by the desktop app.

## Why

Keep runtime, model discovery, transport, and thread behavior in one implementation.

## How

Uses the pinned Codex 0.172.0 app-server and matching dependency patches. The test-only Codex login dependency, Axum WebSocket and zstd fixtures exercise the built-in provider without real credentials or remote model calls.
Ousia's adapter is MIT licensed; Codex retains its upstream license and notices.
