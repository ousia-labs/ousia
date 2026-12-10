# Argument Findings

## What

Expands compact finding selectors into complete source-grounded findings.

## Why

Rust should own evidence bookkeeping instead of asking the model to repeat it.

## How

It resolves propositions, reasoning moves, and missing-premise positions, then
derives anchors, evidence IDs, risk, and verification metadata.
