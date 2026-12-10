# Shared Conversation Context

## What

Immutable analysis checkpoint and provider-neutral conversation preparation.

## Why

Give feedback and Guided conversations one context and synchronization policy.

## How

Derives SHA-1 text versions from stored analyzed and captured current bodies.
The immutable checkpoint supplies source paragraphs and IDs once, without a
duplicate sourceText field. Matching current text references that version;
changed text carries its own paragraphs. Title/edit revision, focus, language,
and proposal outcomes accompany every turn. Storage keeps the original source.
Resumes with unsynchronized exchanges or recovers from the active cycle.
Bindings without a committed versioned-text envelope are rebuilt from saved
dialogue and the existing analysis, since resume overrides cannot replace a
loaded thread's initial context. No reanalysis or alternate context format.
Codex owns OpenAI context capacity and compaction; full saved history is not a
capacity estimate. Preparation has no provider switch or byte-based capacity gate.
Input validation and plain UI message storage stay shared.
