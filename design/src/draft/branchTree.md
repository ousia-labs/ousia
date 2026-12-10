# Branch Tree Operations

## What

Defines root-only creation eligibility, direct branch listing, and deletion IDs.

## Why

Creation and navigation must enforce one branch level while deletion cleanup
must cover every removed document.

## How

Only a known main item with no parent can create a branch. Navigation lists
direct children in canonical backend order. Defensive deletion traversal includes
the selected branch and all descendants, tracks
visited IDs, and excludes unrelated branches. Unknown branches return no IDs.
