# Schema Compatibility

## What

Pure normalization of schemas sent to Codex structured output.

## Why

All structured turns need the same supported schema subset.

## How

Recursively removes unsupported validation keywords while preserving object structure, required fields, and additionalProperties constraints.
