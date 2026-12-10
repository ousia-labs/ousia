# Desktop Guided Executor

## What

Implements the core executor boundary using the selected desktop provider.

## Why

Keep provider and recording details out of shared application rules.

## How

Forwards normal and managed conversation turns, provenance, and thread retirement to InferenceExecutor. Desktop retains both local and OpenAI providers.
