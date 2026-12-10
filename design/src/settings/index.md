# Settings Exports

## What

Defines the public import boundary for settings UI and prerequisite helpers.

## Why

Application composition should not depend on settings internals.

## How

It re-exports the dialog, prerequisite resolution functions, and target type.
