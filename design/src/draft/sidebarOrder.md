# Sidebar Order Operations

## What

Defines scoped order requests, moves, validation, and immutable application.

## Why

Display order must not change document identity, branch numbers, or parentage.

## How

Top-level scopes contain idea IDs; branch scopes contain direct children of a
known main branch. Exact duplicate-free permutations are required. Invalid and
no-op moves are ignored. Reconciliation changes only order and retains current
metadata. Structure fingerprints include ordered identities/parents, not labels
or selection, so unrelated edits do not invalidate a drag.
