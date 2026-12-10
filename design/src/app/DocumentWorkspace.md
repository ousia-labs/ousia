# Document Workspace

## What

Composes the active document, first-analysis command, and completed-analysis panel.

## Why

A document without an analysis needs an action, not an empty conversation panel.

## How

This document-keyed boundary loads snapshots on mount, saved-draft changes, and
after a run settles, even with the panel closed. Post-run loading accounts for
edits during analysis. Loading and load failures cannot imply first use.
Without a snapshot, a reserved top-right header shows Analyze/progress/cancel
and any error/retry. With a snapshot, it shows a labelled Open Analysis command
using the same connected ring-and-outline button. Neither draft command has a
tooltip, and opening an existing analysis does not start inference.
Both place the ring on the left within a compact right-aligned button. Its
outline fits the current label without reserved space; the shared button
animates size and position changes.
The panel requires a completed snapshot; the analysis store opens it on success.
Only self-guided exploration displays feedback markers. The editor stays mounted
when opening or closing the panel, and the header never overlays draft content.
Passes the header into the editor's writing column, not above the whole document.
The outline's full-height left column therefore begins beside that header.
Document action links use shared workspace navigation and the existing settings,
new-document, and branch dialog callbacks. Perspective links target the latest
snapshot's matching feedback. Unavailable analysis shows a localized message without running
inference. Internal links always refer to the active document.
