# Workspace Store

## What

Tracks analysis-panel and document-outline visibility for each document.

## Why

Switching documents should restore panel visibility without mixing branch-specific interface state.

## How

It stores per-document panel state and exposes open, close, restore, reset,
deleted-document forgetting, and active-state clearing operations.
Outline collapse choices are a separate boolean map persisted to localStorage.
Missing or invalid entries default to expanded. Storage failures retain the
choice for the session. Navigation and panel resets preserve outline choices;
document deletion removes them. Analysis-panel state remains session-only.
