# Build Script

## What

Runs Tauri build-time configuration.

## Why

The desktop package needs generated platform metadata and resources before Rust
compilation.

## How

Uses Tauri's build helper with one inlined `article-capture` plugin manifest.
It generates the sole capture-return permission; `capabilities/article-capture.json`
grants it only to the `article-page` remote webview over HTTP(S), never the main
window. Native caller/session checks remain mandatory. Desktop uses Tauri 2.12.5
and tauri-build 2.7.4 with compatible locked runtime/code-generation dependencies;
the patched runtime prevents cross-webview channel-response theft.
