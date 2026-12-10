# Import Browser Adapter

## What

A native desktop window with trusted controls, untrusted website, and hidden processor.

## Why

Local import needs rendered pages without granting websites application access.

## How

Uses pinned Tauri multi-webview support. The native title stays empty and the
website fills the window. macOS installs a public native blur bar and keeps the
trusted controller hidden with background throttling disabled. Other platforms
show its opaque bottom strip. There is no full-window review transition.
The website uses private browsing, HTTP(S)-only navigation, denied popups and
downloads, and only the capture-return capability. A CSP-restricted local
processor handles extraction. Native layout owns resize and scale; teardown
releases toolbar objects and pending state.
Main-frame load events own the source URL; iframe navigation cannot replace it.
Any navigation invalidates pending capture. Capture also refreshes History API
URL changes. The terminal saved state rejects navigation before close.
Session/capture deadlines stay native. Hidden probe creation is debug-only.
