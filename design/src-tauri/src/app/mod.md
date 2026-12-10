# Application Shell

## What

Composes the Tauri application, managed runtime state, plugins, and commands.

## Why

One entry point keeps process startup and shutdown separate from product logic.

## How

It registers native window-state persistence and installs work-area-aware window
sizing, initializes inference and recording services, registers API commands,
and shuts inference down when the app exits.
Registered analysis commands include selected-snapshot loading and persisted overview-reveal marking.
App Store builds install the bundled introduction before inference startup. An
installation failure is logged and retried next launch without blocking the app.
Development builds do not seed personal data.

Registers the shared catalog and atomic selection commands; separate model and optional-reasoning setters are removed.
Registers child-subtree deletion alongside whole-idea deletion commands.
Registers the scoped sidebar-order command alongside document listing.
Manages article-import sessions and registers their scoped commands. Every custom
command passes the native caller/origin guard before dispatch, so remote content
cannot reach document, inference, settings, or account handlers.
Registers the isolated capture-return plugin separately. The pinned Tauri 2.12.5
runtime also prevents foreign views from retrieving queued IPC responses.
Registers the bounded toolbar-presentation command for trusted import controls.
Import capture starts a single native extraction/publication path; no separate
Save or Back command is registered.

Starts only shared Codex inference. No shell plugin or local-runtime lifecycle
commands are registered.

The native manifest declares one application binary. Tauri bundling declares no
external inference binary or runtime resources; development and App Store
scripts build the app directly.

The native library is an rlib used by the desktop binary and tests. Startup has
no mobile entry point or static/dynamic library packaging for mobile bridges.
