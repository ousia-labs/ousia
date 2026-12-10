# Feedback Anchors

## What

Maintains feedback anchor positions as the TipTap document changes.

## Why

Text-level markers should follow surviving text and disappear only when their
source can no longer be resolved. Document-level cause feedback needs no
anchor.

## How

It stores source ranges in a ProseMirror plugin, maps them through transactions, and reports current or deleted anchor states.
Uses `feedbackAnchorBlocks` for rendered-text/position mapping. List item text
retains the parent list's source ordinal, with precise nested-item offsets.
Quote reattachment and revision transitions preserve existing uniqueness and
deleted-copy safeguards rather than attaching ambiguous repeated text.
