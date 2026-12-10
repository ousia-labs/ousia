# Analysis Orchestration

## What

Runs and refreshes document analysis.

## Why

The multi-stage pipeline must remain tied to one draft and publish atomically.

## How

It captures title and text under the document lock before generation. Cause,
argument, expression, comparison, and presentation stages use only that source.
Every refresh generates a new snapshot and reports stage progress; a previous
snapshot supplies comparison context.
Intervening edits do not abort generation or replace the writer's current draft.
Extraction hashes must still match the captured source. Publication retains
cancellation, missing-document, and transactional safeguards. Refresh responses
compare the finished snapshot with a locked read of the current document to
report real freshness, not freshness against the snapshot itself.

Acquires the sole Codex executor before generation and captures its provenance.
No local preparation or runtime-loading stage precedes assessment.
