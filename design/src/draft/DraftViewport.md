# Draft Viewport

## What

Provides the bounded document reading and editing surface.

## Why

The editor, title, markers, and revision overlays need one stable scroll and positioning context.

## How

It places the editor and optional workspace panel in one bounded flex row with
independent scrolling. Chat takes a container-relative width capped at half
the row; it never overlays the draft. Opening and closing mount or unmount the
panel directly, so the draft reflows in the same layout update. Neither panel
presence nor editor width is animated; the editor remains mounted throughout.

The editor owns its writing-column header and top inset. DraftViewport adds no
row above the full document, so the outline can start at the workspace's top
edge while analysis controls remain within the separate writing column.
