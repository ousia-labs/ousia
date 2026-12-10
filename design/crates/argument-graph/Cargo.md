# Argument Graph Crate Manifest

## What

Defines the MIT-licensed `ousia-argument-graph` Rust library and its Serde
dependency.

## Why

The graph model is a pure domain boundary that does not depend on Tauri,
inference providers, storage, or UI contracts.

## How

The Tauri application consumes the crate through a local path dependency. The
crate targets Rust 2021 and derives serializable contracts through Serde.
