# Analysis Change Detection

## What

Compares the six visible analysis perspectives across consecutive snapshots.

## Why

Conversation epochs should reset only where a new analysis materially changes
the selected perspective.

## How

It validates compact comparison inputs, asks the selected provider for a
structured changed/unchanged decision, and falls back to all changed on failure.
