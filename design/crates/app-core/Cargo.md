# Shared Application Core Package

## What

Portable conversation and revision crate above ousia-inference.

## Why

Keep application rules independent of Tauri and storage dependencies.

## How

Depends on shared inference contracts, Serde, UUID, SHA-1, and Chrono. The desktop workspace supplies its locked dependency graph; run core tests with `cargo test --manifest-path src-tauri/Cargo.toml -p ousia-app-core --lib --offline`.
The package declares the project's MIT license.
Standalone Cargo resolution carries the upstream SQLx/SQLite and WebSocket patches
required by its inference dependency.
