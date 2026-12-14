# Draft Sidebar

## What

Renders ideas and one level of branches with their document actions.

## Why

Navigation must expose the shared idea title, branch direction, and hierarchy without duplicating main branches.

## How

It composes `SidebarOrdering` and `SidebarItems`, preserving backend-saved order
and constant branch indentation. Whole-row dragging reorders ideas with
their branches, or siblings within their own main item. No separate grip is shown.
Only the main item expands or collapses the branch list and offers New branch.
Child menus expose deletion, export, and copy; the main menu also deletes the
whole idea. Selection or an available expandable-root change opens that main
item without ancestor traversal. Auto-expansion depends on these stable IDs,
not document-array identity: order saves, metadata updates, and refreshes preserve
manual collapse choices. Loading the selected group still expands it.
An empty list leaves the rows blank and the New document plus pulses to
suggest the first action. Loading and error states retain their messages.
The footer's Settings, New document, and Hide sidebar controls show shared-style
tooltips above the buttons, with localized labels, a 400 ms delay, and 6-pixel offset.
Footer and main-item expansion controls use the shared neutral hover colour.
The three-dot menu button uses a darker 15% black hover overlay to remain
distinct from hovered and selected rows. Document-row selection stays independent.
