# Compact Contract Tests

## What

Tests response-local keys, compact selectors, and assessment revision reporting.

## Why

Rust-owned bookkeeping must remain deterministic as the model contract evolves.

## How

Compact fixtures cover all finding kinds, identity rules, blank responses, and
revision-note warnings. They also verify that assessment links target supplied
source paragraphs without being counted as semantic assessment revisions.
