# Analysis Panel State

## What

Selects the active document's analysis data and actions from the shared store.

## Why

The panel needs a stable, document-scoped view without repeating store wiring.

## How

It combines the current snapshot, selection, conversations, pending turns, composer state, and analysis actions.
It only selects state; `DocumentWorkspace` owns loading so mounting markers or
conversation views does not trigger duplicate reads. Load failures remain
distinct from run errors in the store and are combined for existing panel copy.
