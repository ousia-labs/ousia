# Inference Service

## What

Desktop settings and execution through shared Codex inference.

## Why

Keep account, model selection, cancellation and recordings consistent across desktop workflows.

## How

Persists language and one openAiSelection pair with serialized atomic writes. Catalog reads initialize absent selections; explicit saves validate both model and reasoning depth. Status polling reads the flat shared account state without catalog discovery. Each operation captures a Codex executor and language once. The facade forwards turns, cancellation, thread retirement and shutdown, and adapts development recordings to the shared callback. No alternate provider or settings migration is retained.
