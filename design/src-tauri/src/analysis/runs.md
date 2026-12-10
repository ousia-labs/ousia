# Active Analysis Runs

## What

Tracks cancellable analysis runs by document and run ID.

## Why

Only the active run for a document should publish progress or be cancelled by
the UI.

## How

It stores cancellation handles in a synchronized registry and removes matching
entries automatically when run guards are dropped.
