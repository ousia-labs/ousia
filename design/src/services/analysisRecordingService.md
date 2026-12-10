# Analysis Recording Service

## What

Wraps development-only commands for arming and opening analysis diagnostics.

## Why

Settings should use typed operations without knowing Tauri command names.

## How

It invokes status, arm, disarm, and reports-folder commands and returns the recording state contract.
