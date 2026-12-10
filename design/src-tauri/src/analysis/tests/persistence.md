# Analysis Persistence Tests

## What

Tests snapshot storage, feedback restoration, conversation checkpoints, and
document-level cause feedback.

## Why

Reloaded analyses must preserve meaning and reject stale or malformed data.

## How

The tests use in-memory SQLite databases and representative graph structures.
A multiline document opening passes through integrated-response parsing,
publication, and reload with its complete text and descriptive paragraph links.
Conversation history preserves that opening and its source references when a
later analysis appends the unchanged-perspective message.
Overview cases cover reference reconstruction after reload, original-source
binding after edits, legacy plain text, and atomic rejection of invalid targets.
Reveal cases cover additive migration, idempotent marking, reload, document
ownership, and independence between old and new snapshots.
Edit-during-analysis cases preserve the original source, title, hash, and
references while reporting stale freshness without replacing the current title.
Deleted-document publication must roll back and cannot recreate the document.

Checkpoint projection assertions verify cause assessments, full argument evidence, focus keys, and analysis-source text survive persistence. Shared-cycle reset and publication checks live in the conversation adapter.
Persisted missing premises and other argument kinds remain present in checkpoints;
linked cause and argument feedback stay separate.

Test fixtures supply explicit OpenAI model provenance, with no inferred model default.
