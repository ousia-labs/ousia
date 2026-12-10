# Argument Test Fixtures

## What

Builds validated argument extraction values from current integrated responses.

## Why

Snapshot and persistence tests need realistic analysis values without running a
model.

## How

The test-only helper parses the same integrated contract used in production and
packages its result as an extraction.
