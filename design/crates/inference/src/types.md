# Inference Contracts

## What

Provider, language, readiness, provenance, reasoning, and turn contracts.

## Why

Keep analysis and conversations on one provider contract without duplicate protocol types.

## How

Text and JSON-schema turns share roles, output contracts, and provenance. Managed conversation requests carry provider-thread bindings, canonical message IDs, seed/sync history, and the current user turn; responses carry current/retired thread IDs. OpenAI is the only provider ID. Provenance requires an explicit captured model; there is no default model. Readiness describes account access, with no model-loading or idle states.
