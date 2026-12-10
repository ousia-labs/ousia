# Analysis Overview

## What

Renders summary prose with a once-only writing animation and paragraph links.

## Why

A new summary should appear like other assistant responses without replaying
when the writer returns to it.

## How

The panel keys this component by snapshot ID. It captures animation eligibility
on mount and marks the summary revealed when typing starts. The shared typing
renderer handles reduced motion and links; the analysis store persists the flag.
Leaving mid-animation shows the full summary next time.
Reads the registered live editor source, including unsaved title/body edits,
and compares it with the captured title/text using the shared source helper.
Without a mounted source it uses saved snapshot freshness. A localized shared
notice precedes stale summaries without changing prose, links, animation state,
or model context. Undoing edits removes the notice when the source matches again.
