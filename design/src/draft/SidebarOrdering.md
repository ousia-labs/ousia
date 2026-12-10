# Sidebar Drag Lifecycle

## What

Owns dnd-kit activation, sortable scopes, accessibility, and drag completion.

## Why

Clicking and dragging need distinct behavior without a separate grip or hover cursor.

## How

Pinned current dnd-kit packages start sorting on the first pointer movement
with a zero-distance constraint and no hold timer. Stationary clicks stay native.
Pointer activation covers the label and blank row space; menus and expansion
are excluded. Space/vertical arrows reorder from focused labels; Escape cancels
and Enter opens. Scope-specific types and acceptance prevent nesting/transfers.
Default feedback moves the complete source and auto-scrolls the sidebar. The
main-row target is separate from group preview geometry so expanded branches
do not move the drop hitbox or block upward sorting into the first position.
Main-item pointer drags use dnd-kit's pointer-intersection detector, without
whole-preview overlap fallback, so tall groups cannot skip extra rows. Branches
and keyboard activations retain default collision detection; keyboard sorting
remains dnd-kit's scoped arrow handling with synthetic movement coordinates.
The cursor plugin uses grabbing while dragging; CSS also shows it immediately on
eligible pressed rows. Resting and hover cursors stay default.
Localized instructions and announcements describe movement.

Render a stable local snapshot during optimistic DOM sorting. Membership/order
changes or conflicting actions cancel and refresh. Drop commits once, blocks
further drags while saving, and reconciles from current props. Cancelled/no-op
drags do not save; post-drag clicks are suppressed until the next interaction.
Unmount cancels active dragging and lets dnd-kit release its styles and listeners.
