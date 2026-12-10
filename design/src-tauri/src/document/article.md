# Imported Article Documents

## What

Creates ordinary sidebar drafts with optional article provenance.

## Why

Imported essays need existing editing/branch/analysis behavior and a stable source URL.

## How

Under the document-tree lock, writes a new UUID-owned draft and transactionally
registers its root, number, sidebar position, and article_sources metadata. URL,
original title, timestamp, and body hash persist independently of edits. Repeated
confirmation is idempotent; conflicts never overwrite existing files. Failed
publication removes only newly created files. Branches copy provenance and document
deletion cascades it. Tests use isolated storage, never the user's database.
Reopen tests retain source identity and feed saved/edited imported Markdown into
the normal versioned conversation and paragraph-reference validation contracts.
