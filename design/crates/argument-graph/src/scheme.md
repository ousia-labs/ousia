# Inference Schemes

## What

Defines support, attack, and dependency nodes in the argument graph.

## Why

Inference relationships must be represented as nodes so multiple premises can
lead to a conclusion without direct proposition-to-proposition edges.

## How

A scheme has a typed node ID, a relationship kind, and an optional descriptive
label. Edges connect proposition inputs to the scheme and the scheme to its
conclusion.
