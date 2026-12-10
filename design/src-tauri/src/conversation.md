# Desktop Conversation Cycle Storage

## What

SQLite adapter for one shared conversation cycle per document/branch.

## Why

Keep model history and provider bindings independent of UI mode storage.

## How

Loads/writes app-core Cycle in document_conversations, rejects missing or mismatched active state, and resets on successful analysis publication. Explicit branch copies remap message/focus/document/snapshot IDs and clear provider bindings. Host transactions commit this row with UI publication. Tests cover persistence, reset, isolation, and document-delete cascade.
