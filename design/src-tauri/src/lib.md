# Backend Library

## What

Declares the backend domains and exposes the desktop application entry point.

## Why

The crate root should describe composition without owning application or domain
behavior.

## How

It keeps domain modules internal and re-exports the application entry point.
The compiler recursion limit is 256 to support optimized layout queries for
embedded Codex request-handler futures; runtime stack sizes are unchanged.

The conversation module owns desktop persistence of the shared analysis-cycle state; common policy lives in app-core.
The article_import module owns the isolated desktop URL-import adapter.
