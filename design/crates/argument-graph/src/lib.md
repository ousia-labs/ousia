# Argument Graph Library

## What

Declares the crate modules and exposes the public argument-analysis API.

## Why

Consumers should depend on one deliberate domain surface rather than internal
module paths.

## How

The library re-exports graph, analysis, cause, source, and validation types plus
the shared finding-error collector. Its inline tests exercise valid and invalid
complete analyses, independent finding failures, and duplicate findings.
