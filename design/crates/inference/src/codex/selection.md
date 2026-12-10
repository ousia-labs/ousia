# Shared OpenAI Selection

## What

Canonical serializable model/reasoning pairs, catalog choices, and ready/needs-selection/unavailable/error states.

## Why

Settings and execution must use the same choices without fallback or a fixed effort enum.

## How

Only absent preferences resolve the advertised recommended model/default depth. Saved pairs validate exactly and remain visible when unavailable. Model-change proposals retain a supported depth or require a choice. Malformed/obsolete preference shapes are incompatible, not migrated. Future advertised effort IDs remain strings.
