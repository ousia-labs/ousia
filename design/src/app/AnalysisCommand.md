# Analysis Command

## What

Shared Analyze/progress/cancel button for the first-run draft header and the
workspace panel, including unchanged-draft confirmation.

## Why

Both entry points must use the same prerequisites and run lifecycle.

## How

It delegates prerequisites and requests to the analysis store, routes settings
requirements only for its active document, and reuses delayed cancel intent.
Both locations use the connected labelled ring button without a tooltip.
Idle labels are Analyze before the first completed snapshot and Analyze again afterward.
Only the visible progress or cancel label participates in layout, so its outline
grows and shrinks with the text using the ring button's short transition. Labels wrap rather
than truncate. The ring stays on the left; status and cancellation remain
accessible. Initial cancel hover is delayed; after the pointer leaves during
the run, returning reveals cancel immediately. Keyboard focus stays immediate.
