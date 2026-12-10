# Document Ordering

## What

Persists main-item order and per-parent direct-branch order.

## Why

Reordering must be atomic and independent of stable numbers and document state.

## How

Structural operations share the tree lock. Immediate SQLite transactions
validate exact duplicate-free current membership, then write only sidebar
positions. Unknown parents, roots in branch lists, foreign IDs, and stale lists
are rejected before writes; unchanged lists perform no updates. Root insertion
prepends an idea; branch insertion appends within its parent. No file, content,
analysis, conversation, timestamp, selection, or identity is modified.
