# Assessment Contract

## What
Pure assessment parsing, normalization, and validation.

## Why
Keep model-response validation independent of storage.

## How
Normalizes assessments with defaults for missing lenses, trims prose, checks cause
articulation/adequacy/risk invariants, and parses model JSON independently of
database or Tauri APIs.
