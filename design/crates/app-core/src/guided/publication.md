# Guided Publication

## What

Pure opening, epoch, and completed-turn UI transitions.

## Why

Revalidate results against fresh storage without holding locks during inference.

## How

Retains UI history across epochs, supersedes unresolved proposals, and adds one opening. Validates captured document/focus, suppresses duplicate request IDs, appends plain user/reply text together, and creates pending or stale proposals from the current revision. The desktop workflow publishes this result together with the shared cycle and binding.
