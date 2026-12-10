# Workspace Panel

## What

Owns the overview, self-discovery, and Guided revision tab surface.

## Why

The three analysis views should be mutually exclusive while sharing one analysis lifecycle and header.

## How

It derives view selection from the stores and shares navigation with document
links, then routes to the appropriate panel content. `AnalysisCommand` provides
the shared start/progress/cancel control;
the store owns completion and Guided preparation independently of panel lifetime.
The header uses the same connected ring-and-label button as the draft commands,
without a tooltip, with its ring anchored on the left. Command and progress
labels wrap in narrow columns; the header can grow vertically while mode and
close controls retain their space.
View buttons use the same shared neutral background for selection and enabled
hover; selected icons remain darker and expose their tab selection state.
`DocumentWorkspace` loads the snapshot and mounts the panel only when a completed
one exists, including stale snapshots. A new snapshot restores the Guided view
when Guided is the working mode. Reanalysis retains the existing views and
read-only previous feedback; Summary remains separate from working mode.
