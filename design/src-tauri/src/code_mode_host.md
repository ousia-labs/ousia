# Codex Computation Helper

## What

Desktop entry point for upstream Code Mode.

## Why

Native JavaScript tools require an executable worker beside Ousia.

## How

Tauri builds and bundles `codex-code-mode-host` as a second Cargo binary. The entry point calls upstream gRPC transport and UI-worker dispatch directly. V8 runs without JIT, so App Store signing needs only sandbox inheritance. It contains no inference policy or JavaScript implementation.
