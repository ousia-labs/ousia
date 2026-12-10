# Document Store

## What

Owns active document metadata, idea trees, save versions, and the editor mutation bridge.

## Why

Navigation and revision actions need coordinated frontend state while files and SQLite remain backend-owned.

## How

It updates shared titles and branch labels, flushes queued saves, tracks unsaved
versions, and applies authoritative revisions through the registered editor.
The same bridge reveals validated paragraph references without changing the
editor selection.
Its `readSource` bridge reads the live title and Markdown without flushing or
persisting. Store edit notifications let overview freshness include pending edits.
