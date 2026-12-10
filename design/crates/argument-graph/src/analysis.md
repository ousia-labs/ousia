# Document Argument Analysis

## What

Defines the complete document-level argument result: graph, inferences,
Coherence and Cohesion views, argument findings, and cause views.

## Why

These records refer to one another and need one canonical contract that rejects
structurally inconsistent analysis before the application publishes it.

## How

Validation first checks the graph and source spans, then verifies inference
connections, ordered document and graph-grounded cause views, finding-specific
reference shapes, argument anchors, missing premises, risk metadata, and
duplicate findings.

`argument_finding_errors` collects independent finding errors in input order once
graph/inference construction succeeds. Complete validation uses the same checks
and reports the first error. Unsupported claims cannot be conclusions of offered
support or inferences with missing premises; flaws in those paths need specific
inference findings. No invalid finding is silently removed or reclassified.
