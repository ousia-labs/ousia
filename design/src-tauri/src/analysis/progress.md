# Analysis Progress

## What

User-visible stages of an explicit Analyze run.

## Why

Keep progress stable without exposing transport details.

## How

Builds one five-stage plan, adding comparison for a later analysis. Generation starts at perspective assessment; there is no model-loading stage. Emits ordered Tauri events, bounds summaries, and reports completion, cancellation or failure.
