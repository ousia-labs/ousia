# Integrated Argument Tests

## What

Tests the production integrated response contract and grounding behavior.

## Why

Coverage, qualifications, selectors, and repair diagnostics are publication
boundaries.

## How

Fixtures exercise valid and invalid integrated responses without live inference,
including actual request assembly for initial and repair turns. Both carry the
shared document-opening guidance; the paragraph-finding contract stays focused.
Regression cases collect two invalid unsupported claims in one repair request,
retain their local keys, and accept justified missing-premise findings without
changing the graph. They cover supported conclusions with and without gaps,
independent coverage errors, and suppression of checks dependent on broken graphs.
