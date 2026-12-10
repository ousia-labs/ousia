# Sidebar Items

## What

Renders sortable main-item groups, single-level branch rows, and item menus.

## Why

Whole-row pointer dragging must coexist with navigation and independent controls.

## How

Each main sortable wraps its visible branches; each branch sortable wraps only
that branch. The main sortable's drop target is its main row, independently of
the expanded group height; its source and feedback remain the complete group.
Label buttons remain keyboard activators, while the complete row
activates pointer dragging. Expand and menu controls are excluded. Menu state
disables drag activation. Rows preserve existing styling, selection, and actions.
Sortable containers have no entrance fades or index-dependent animation styles.
Dnd-kit owns movement/drop animations, so DOM sorting and save reconciliation
keep the source and its visible branches opaque, matching branch-only dragging.
