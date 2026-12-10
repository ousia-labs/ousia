# Argument Edges

## What

Defines a directed edge between two argument graph nodes.

## Why

Explicit edge identities and endpoints make reasoning relationships
serializable and independently validatable.

## How

Each edge stores an edge ID plus source and target node IDs. Graph validation
checks endpoint existence and permitted topology.
