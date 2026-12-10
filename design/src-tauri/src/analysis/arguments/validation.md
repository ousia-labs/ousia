# Argument Validation

## What

Validates paragraph coverage, local references, revision notes, and visible
argument prose.

## Why

Malformed model bookkeeping must fail before an analysis snapshot is published.

## How

It collects independent issues, removes duplicates, maps validation failures
back to response-local keys, derives changed assessment paths from typed
revision scopes, validates opening links against the captured paragraphs, and
reports non-fatal revision-note warnings. Link markup does not count as a
semantic assessment revision.
Unsupported-claim diagnostics identify the response-local proposition and incoming
reasoning moves from the constructed inferences, including during early collection
of multiple finding errors.
