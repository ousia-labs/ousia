# Proposal Decisions

## What

Proposal splitting, keep/reject/undo, and sibling rebasing.

## Why

Allow independent review while protecting manual edits.

## How

Splits new replies into individual text edits and a move group. Keeping rebases same-message siblings through the paragraph mapping; undo requires the latest kept revision. Stored records already use the canonical shape; no load-time batch conversion.
The desktop workflows use the same stale-proposal check when loading current documents.
