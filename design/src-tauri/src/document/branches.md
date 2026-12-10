# Document Branches

## What

Manages single-level idea branches, creation, selection, labels, shared titles, and
whole-idea deletion.

## Why

Writers need independent continuations that preserve their originating document
state while remaining grouped under one idea.

## How

Only the main item can create branches. Source validation rejects child or
unknown documents before recovery or draft-file writes. Creation clones the
main item's selected analysis and conversations transactionally, keeps the
title shared, and gives each branch independent state.
Optional article provenance is copied in the same branch-creation transaction.
Ideas and branches are listed by saved sidebar position, with the main branch
first. Root/child insertion delegates placement to `ordering` without changing
stable numbers. Selection, creation, and whole-idea
deletion share the structural lock with subtree deletion in `branch_management`.

Branch copies remap canonical active-cycle exchanges to cloned UI message/focus IDs and the new document/snapshot, preserving order but never sharing provider bindings. Deletion collects the one cycle binding per document. Tests verify root-only creation, source isolation, and cloned envelope identities.
