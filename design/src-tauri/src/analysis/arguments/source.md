# Argument Source Grounding

## What

Resolves model quotations to exact source spans.

## Why

Feedback placement requires source text rather than approximate quotations.

## How

It accepts exact or whitespace-equivalent passages, strips one harmless outer
quote pair, rejects ambiguity, and validates paragraph-qualified anchors.
