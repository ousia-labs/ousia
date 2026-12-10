# Sidebar Order Persistence

## What

Saves one scoped sidebar order through document IPC.

## Why

Optimistic movement needs serialized saves and recovery without losing newer edits.

## How

Validate against the current store, capture previous IDs, optimistically apply
the order, and issue one save. A synchronous pending guard blocks overlapping
saves. Failure reloads authoritative documents; if reload also fails, restore
only the previous order against current metadata. Show a localized error and
release the busy flag. Document selection and content are not changed.
