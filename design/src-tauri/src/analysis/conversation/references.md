# Conversation Opening References

## What

Builds paragraph links for cause, Coherence, and Cohesion opening messages.

## Why

Document-level readings need inspectable source grounding without interrupting
the response with detached quotations or exposing internal paragraph numbers.

## How

It delegates opening prose to the shared analysis paragraph-link resolver,
which rewrites destinations to reference IDs and attaches captured paragraph
text, position, and revision while preserving the explanatory sentence.
