# Analysis-cycle Conversation

## What

Canonical cycle, focus-labelled model exchanges, and one provider binding per document and snapshot.

## Why

Share dialogue across modes and markers without carrying earlier analyses into a new cycle.

## How

Resets only model history on a new snapshot; UI history remains host-owned. Records Guided openings once, validates identity and committed order, suppresses retries, and atomically advances the provider cursor with each exchange. Every committed exchange advances the Codex cursor; repaired turns clear it. Retired bindings remain until a replacement is published.
Context-specific regression coverage lives in `context_tests`; lifecycle and
cross-focus coverage lives in `tests`.
