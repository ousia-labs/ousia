# Argument Atoms

## What

Defines proposition nodes, their claim or premise role, their stated or
inferred origin, source spans, and the graph's atom-or-scheme node union.

## Why

Reasoning content must remain distinct from the inference schemes connecting
it, while preserving whether each proposition came from the document.

## How

Constructors create atoms without source evidence and add exact spans
explicitly. Typed accessors expose atoms and schemes without unchecked casts.
