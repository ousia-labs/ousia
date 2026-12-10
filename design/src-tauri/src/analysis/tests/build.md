# Analysis Build Tests

## What

Tests report generation and pending snapshot construction.

## Why

Feedback ranking, UTF-8 anchors, expression projection, and publication failure
behavior are user-visible analysis guarantees.

## How

The tests build snapshots in memory and exercise invalid and rollback paths.
Public snapshot fixtures include overview references and an unseen reveal flag.
Wire assertions include the captured source title alongside its source text.

Conversation assertions inspect the complete shared checkpoint, including full graph evidence, instead of a selected-focus grounding blob.
The stored checkpoint also goes through shared feedback preparation: equal
current text references the analysis version, with no duplicate paragraph body.

Test fixtures supply explicit OpenAI model provenance, with no inferred model default.
