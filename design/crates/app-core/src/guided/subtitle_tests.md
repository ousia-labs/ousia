# Subtitle Revision Tests

## What

Focused shared-core heading revision regressions.

## Why

Subtitles must round-trip without breaking exact-source validation or block IDs.

## How

Exercises subtitle-preserving edits with inline formatting, addition/removal,
stable block IDs, stale-source rejection, and rejection of other heading levels
or heading starts inside a paragraph. Tests require no inference runtime.
