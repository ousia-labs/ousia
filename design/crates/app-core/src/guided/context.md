# Guided Context

## What

Guided adapter to the common conversation contract, input validation, and repair preparation.

## Why

Keep Guided-specific proposal state separate from shared cycle policy.

## How

Validates UUID requests and message length, projects active-cycle proposal outcomes, and delegates preparation with the existing Guided conversation ID as focus. Builds one schema-repair request using the captured checkpoint, dialogue, and current turn.

The adapter has no provider argument; shared preparation always targets Codex.
