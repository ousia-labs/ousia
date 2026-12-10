# Application Paths

## What

Defines application data, document, database, timestamp, and draft hash
helpers.

## Why

Storage modules need consistent platform-resolved locations and revision IDs.

## How

It resolves Tauri path roots, creates required directories, derives per-document
paths and emits UTC timestamps. Draft hashing delegates to app-core's exact-body
content identity, also used by conversation preparation.
