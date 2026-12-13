# Import Command Boundary

## What

Native caller and navigation authorization for all desktop custom commands.

## Why

A remote child webview must not inherit workspace authority. Local import
controls and processing views also need less authority than the main window.

## How

Checks native view and window labels, origin, and path before dispatch.
Only the main workspace accepts the empty path at `tauri://localhost`, the
slash root, or `/index.html`. Packaged origins must match Tauri's scheme and
host without credentials or an extra port. Development uses the configured
server origin. Import controls and the processor require their exact HTML
paths and narrow command allowlists. Controls can read state, present the toolbar,
capture and cancel; no separate save or navigation command is retained.
Only the trusted controls can send bounded
toolbar presentation; neither the website, processor, nor main workspace can.
Layout is native-owned with no arbitrary resizing IPC.
The website may only return a capture; session validation then rejects
unsolicited/stale tickets. Plugins remain capability-gated;
only `article-capture:allow-article-capture-result` is granted to the website.
Tauri 2.12.5 separately scopes queued internal-channel responses to their owning
webview. Navigation permits only credential-free HTTP(S).
Denial tests exercise retained workspace APIs, including revision reads.
