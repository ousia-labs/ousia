# Argument Contracts

## What

Defines model-response structures and the internal result passed to analysis.

## Why

The external JSON contract must remain distinct from validated graph objects.

## How

Serde types capture response-local keys, graph-grounded cause views, selectors,
and typed assessment revision scopes. Validated results carry canonical graph
IDs, Rust-derived revision paths, and source coverage.
