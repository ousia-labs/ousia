# Ordering Tests

## What

Exercises saved ordering with isolated SQLite fixtures.

## Why

Scope validation, rollback, and initialization must protect authored state.

## How

Cover both scopes, actual document listing, unchanged identities/metadata,
invalid requests, trigger-induced rollback, no-op writes, once-only initialization,
new-item placement, deletion, and reopen persistence. Temporary databases never
touch the running app's data.
