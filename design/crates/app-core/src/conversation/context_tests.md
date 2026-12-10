# Versioned Context Tests

## What

Synthetic regressions for text identity, deduplication, and provider capacity.

## Why

Large valid documents must reach Codex without losing exact edit/citation text.

## How

Covers equal, edited, reverted, renamed, Unicode, whitespace, and formatted text;
subtitle/list proposals and references; unchanged checkpoint/schema repair;
large first turns and saved history without application byte limits. A recording
executor proves full context delivery and unchanged application state on provider
failure. Native adapters and embedded transport have separate integration tests.
An unverified provider context is rebuilt with the same analysis and saved
dialogue before emitting a checkpoint text reference.
