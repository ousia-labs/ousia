# Argument Graph Construction

## What

Converts a raw integrated response into canonical graph-backed analysis.

## Why

Models use response-local keys while persisted analysis requires stable IDs and
validated relationships.

## How

It resolves propositions and moves, assigns IDs, expands selectors, constructs
cause views without UI-placement anchors, validates the complete analysis, and
returns the integrated result. Opening paragraph targets are validated before
the result can be published.
Once graph construction succeeds, the shared finding validator collects all
independent finding errors alongside coverage and other input errors. This lets
the single repair address every known invalid finding rather than revealing one
at a time. Broken graph construction skips dependent finding checks; full
analysis validation remains mandatory before publication.
After complete reference and relationship validation, it clears coverage lists
for causes marked absent in the final assessment. The graph, findings, other
cause views, and assessment remain intact; removed links are returned for
development diagnostics rather than triggering a repair.
