# Analysis Conversation Adapter

## What

Desktop follow-up entry points and separate UI histories for perspectives and feedback markers.

## Why

Keep replies attached to their captured focus while sharing one model thread across the analysis cycle.

## How

Validates snapshot/context and UUID requests, acquires the shared document lease, and projects checkpoint, current draft, focus, and proposal outcomes into app-core. Uses the same generation/repair rules as Guided. Publishes user/reply, proposals, canonical cycle, and binding transactionally after revalidation. Analysis-generated reports remain UI presentation, not repeated model-history seeds. Paragraph links and reveal state retain their existing storage rules.

Preparation receives no provider choice; execution always uses shared Codex inference.
