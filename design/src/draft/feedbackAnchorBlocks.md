# Feedback Anchor Blocks

## What

Rendered text and precise editor positions for paragraph, subtitle, and list blocks.

## Why

List text includes structural positions that cannot be treated as plain offsets.

## How

Keeps one block ordinal per top-level list and records each descendant textblock's
rendered text span and ProseMirror range. Joins item text with newlines and maps
quote offsets to actual ranges, including nested/marked items and hard breaks.
Reverse mapping supports accepted revision transitions without guessing offsets.
