# List Revision Tests

## What

Shared-core list edit and source-identity regressions.

## Why

Formatting must not silently split list passages or bypass exact-source validation.

## How

Checks marked/nested/continued lists as one source block, preserving following
IDs, creation/type switches/removal, and rejection of mixed root blocks or
unsupported list contents. Requires no credentials or live inference.
