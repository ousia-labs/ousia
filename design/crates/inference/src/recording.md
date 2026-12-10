# Turn Diagnostics

## What

Host-independent, redacted app-server event recording.

## Why

Retain useful provider errors and usage without coupling inference to desktop storage.

## How

An optional callback receives typed notifications for the selected analysis thread and turn, including upstream errors, terminal status, reasoning summaries, and token usage. Structured metadata is recursively redacted. No patched incomplete-response payload is required; the full account event bus and internal child/tool transcript are not serialized.
