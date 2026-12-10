# Graph Identifiers

## What

Defines distinct serializable identifier types for nodes and edges.

## Why

Typed IDs prevent graph references from becoming interchangeable free-form
strings throughout the domain model.

## How

Both wrappers provide construction, string access, display formatting,
equality, hashing, and transparent Serde representation.
