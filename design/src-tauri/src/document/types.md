# Document Contracts

## What

Defines serializable document, branch, creation, and subtree-deletion records.

## Why

The document domain owns the hierarchy presented through the Tauri boundary.

## How

The records preserve shared idea titles, branch labels, active selection,
per-branch working mode, and revision-bound paragraph reference targets.
Main items have no parent; branches refer directly to their main item.
Deletion returns the removed document IDs and the surviving active branch.
Paragraph references and targets are re-exported from app-core, not duplicated.
