# Analysis Store

## What

Owns per-document analysis snapshots, selection, conversations, pending turns, and progress.

## Why

Overview and feedback workflows need coordinated optimistic state while SQLite remains canonical.

## How

It deduplicates loads, guards results with run identifiers, preserves conversation drafts by context, and delegates persistence to the analysis service.

Snapshot load failures and prerequisite checking are document-scoped. Loads do
not erase run errors or replace a newer completed snapshot; active runs skip
redundant loads. Requests check provider setup and unchanged-draft confirmation,
then claim the run before awaiting cancellation or saves to prevent duplicates.
Guided preparation and successful first-run panel opening live here, independent
of mounted views. Background completion never opens another document's panel.
Newly loaded or completed snapshots select Overview when available. Coherence's
opening is preloaded independently; entering Self-guided prefers active
Coherence unless an active feedback selection already exists. Missing Coherence
falls back to ranked active feedback. Snapshots without Overview retain a
matching perspective or use the default feedback item. Same-snapshot reloads
and panel reopening preserve selection. Guided mode stays independent.

Overview reveal is marked optimistically at animation start and persisted per
snapshot. Same-snapshot reloads preserve that flag; late persistence results
cannot change a replacement snapshot or recreate a deleted document's state.
Deletion forgets the document's state and progress timer. A session-local set
of deleted identities prevents late loads, failures, and run events from
recreating their state.
