# Guided Workflow Tests

## What

Canonical context, identity, publication, repair, and cancellation checks.

## Why

Test shared behavior without Tauri or a live model.

## How

Uses fixed checkpoints and a fake executor to check revision/timestamp contracts,
turn-envelope context, duplicate replies, stale documents, full checkpoint
delivery to Codex, user-input length validation, repair limits, and
publication-dependent cleanup. Cross-focus lifecycle tests live in
conversation/tests; versioned context and provider failures in context_tests.
