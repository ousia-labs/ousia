# Application Orchestrator

## What

Coordinates document navigation, editing, analysis, settings, dialogs, and workspace state.

## Why

Cross-feature lifecycle work needs one composition root while domain state remains in stores and services.

## How

It selects documents, flushes pending saves before mutations, routes analysis prerequisites, and composes the shell and modal workflows.

The active document's keyed `DocumentWorkspace` owns snapshot loading, draft
layout, the top-right analysis entry point, panel visibility, and marker gating.
Document navigation restores panel state; analysis data loads through that workspace.
The orchestrator routes provider prerequisites to Settings and continues to
receive run progress regardless of which workspace surface is mounted.
The settings, new-document, and guarded branch dialog callbacks are also available
to document action links; following one opens the existing dialog without
immediately creating a document or branch.
The same dialog can launch the isolated article-import window. A targeted completion
event refreshes the sidebar and opens the saved draft after flushing pending edits;
opening failure leaves the saved document available for manual selection.
When the document list loads empty, the full document pane centers a static
Ousia ring using the shared brand gradient. The same condition sets
`data-empty-workspace` for the sidebar's New document pulse. Loading and
errors keep the pane blank and the plus still.
The sidebar's new-document action opens title entry with an article import option.
Branch creation requires a known main item both when opening the dialog and
when submitting; the backend independently enforces the same restriction.
Sidebar order persistence delegates to `useSidebarOrder`. Conflicting dialogs
and document actions disable drag activation. Navigation applies selection to
the latest document list after IPC, preserving concurrent order/metadata updates.

Child deletion confirms the selected subtree, flushes an affected
draft, blocks editing/navigation during removal, cancels work, and clears deleted
document state. Backend-returned selection opens the surviving parent when the
active branch was removed; unrelated branches and ideas remain available.
