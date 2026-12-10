# Argument Graph

## What

Owns the node and edge collection, optional major claim, graph queries, and
core structural validation.

## Why

The application needs a trustworthy reasoning structure before attaching
findings, cause views, or conversations to it.

## How

Queries resolve nodes and inference paths by typed IDs. Validation rejects
duplicates, invalid origins and spans, unknown endpoints, direct atom links,
empty schemes, and invalid major claims, then checks source bounds when given
the original document.
