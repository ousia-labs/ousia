# Conversation Execution

## What

Shared asynchronous generation, response validation, repair, and thread cleanup.

## Why

Keep one execution lifecycle for feedback and Guided conversations.

## How

Runs a managed conversation, validates citations and proposed edits, and permits one repair with original context. Canonical replay uses the validated raw JSON, including repaired output. Failed, repaired, or unpublished current threads are retired; obsolete bindings are retired only after successful host publication.
