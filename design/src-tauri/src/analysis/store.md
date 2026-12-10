# Assessment Helpers

## What
Shared assessment validation exports and recommended-cause selection.

## Why
Analysis stages need consistent assessment validation and a deterministic starting cause.

## How
Re-exports parsing, normalization, and completion checks from assessment_contract.
Selects a cause with an opening by highest risk, breaking ties in cause order.
Native workflows own assessment construction; snapshot persistence serves the UI.
