# Workspace Navigation

## What

Shares view selection between panel tabs and document action links.

## Why

A link must select its view even when another panel view is already open.

## How

Overview selection takes precedence over the persisted working mode. Mode
navigation clears overview selection, preserves feedback selection where
possible, and opens the panel. Perspective links select the active matching item
from the current snapshot, rechecking document and snapshot identity after mode
changes. Missing or dismissed perspectives cannot select unrelated feedback.
Guided navigation prepares its stored epoch
without inference. Missing snapshots, unavailable overviews, busy mutations,
and navigation away are guarded. Settings and creation links invoke the existing
dialog callbacks; they require no analysis and do not immediately create anything.
No action starts analysis or sends a message.
