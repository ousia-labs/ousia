# Desktop Guided Storage Tests

## What

Epoch openings, shared-cycle attribution, reference persistence, and revision-journal recovery.

## Why

Keep desktop-specific persistence safe around the common core.

## How

Uses SQLite and temporary draft files for idempotent Guided openings, exact references, and conflict-safe recovery of interrupted edits. Shared cycle tests own cursor/ordering rules; portable proposal tests live in app-core.

Test fixtures supply explicit OpenAI model provenance, with no inferred model default.
