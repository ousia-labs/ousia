# Analysis Panel

## What

Renders the selected analysis overview or feedback conversation and its composer.

## Why

Writers need one contextual surface for reviewing findings and discussing the active issue.

## How

It derives the selected content from analysis state, presents messages with
one-time reveal behavior, and submits or cancels feedback turns. While a new
analysis runs, the previous content remains muted and readable without a
composer. Validated paragraph citations in completed assistant turns reveal
their source in the editor.
The shared composer owns the localized “Explore…” placeholder for every desktop
conversation mode. During generation its send button stays disabled with the
normal arrow; the pending response control supplies the single breathing ring
and “Thinking…” status, retaining cancellation.
The shared no-analysis state is blank when idle or running, with no greeting
or composer. Snapshot loading and errors use plain status/alert presentation,
with retry for errors, rather than assistant messages.
The snapshot-keyed `AnalysisOverview` uses the shared reference-capable renderer
and animates only on first opening. Its links dispatch captured paragraph
references through the editor reveal/highlight action, including during reanalysis.
