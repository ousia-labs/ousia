# Shared Model Catalog

## What

Explicit paginated reads of Codex's current picker-visible catalog.

## Why

Avoid a second freshness policy hiding updates already received by the app-server.

## How

Every reload calls model/list for the current built-in provider, preserves all advertised effort IDs and ordering, serializes concurrent reads, and detects repeated cursors. Codex owns account partitioning, online refresh, cache, and fallback. The contract labels results codex_managed_snapshot, never verified network freshness; surfaced RPC/account failures become an error state.
