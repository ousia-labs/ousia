# Workspace Store

## What

Tracks whether the analysis workspace is open for each document.

## Why

Switching documents should restore panel visibility without mixing branch-specific interface state.

## How

It stores per-document panel state and exposes open, close, restore, reset,
deleted-document forgetting, and active-state clearing operations.
