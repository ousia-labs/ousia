# Source Spans

## What

Defines byte ranges that ground stated propositions in the analyzed document.

## Why

Exact source locations let the application verify model output and place
feedback without treating reconstructed text as a quotation.

## How

A span stores start and end byte offsets. Graph validation checks ordering,
document bounds, and UTF-8 character boundaries.
