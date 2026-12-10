# Analysis Service

## What

Defines the frontend IPC boundary for snapshots, feedback, conversations, progress, and cancellation.

## Why

Analysis stores need typed product operations independent of Tauri payload details.

## How

It maps document and run identifiers to backend commands and returns typed snapshots and conversation state.
`markOverviewRevealed` persists first opening by document and snapshot ID.
