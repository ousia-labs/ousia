# Settings Contracts

## What

Language, working mode, OpenAI provenance, account readiness and saved selection.

## Why

Desktop callers need an exhaustive view of the sole inference backend.

## How

InferenceState is a flat account status. Settings carry language and one optional openAiSelection pair; the extensible catalog lives in openAiSelection.ts. The only provider ID is openai for provenance. No provider selection, hardware, installation, idle or loading-model contracts remain.
