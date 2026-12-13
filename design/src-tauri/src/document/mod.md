# Document Storage

## What

Owns document metadata and canonical draft files.

## Why

File writes, SQLite metadata, branch titles, imported sources, and stale
analysis state must change coherently.

## How

It serializes operations per document, validates titles, writes drafts
atomically, and updates metadata. Revision-aware saves include the title and text;
the internal draft reader supports analysis, export, and revision operations.
Title validation delegates to app-core's canonical desktop-standard rule.
The welcome module installs each introduction edition once as a separate editable draft.
Branch management owns subtree deletion; structural
mutations share a tree lock alongside existing per-document write locks.
Root creation shares the structural lock with branch mutation and ordering.
The article module creates ordinary imported drafts and stores/clones provenance.
The ordering module owns display positions without changing authored state.
