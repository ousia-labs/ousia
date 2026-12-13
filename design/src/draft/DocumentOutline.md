# Document Outline

## What

Shared Tiptap Table of Contents integration and document navigation.

## Why

Navigation follows the editor's live subtitle anchors without a second scanner.

## How

The hook configures the official extension for heading nodes and a flat outline,
keeps anchor updates in React, and binds scroll tracking to the actual
Radix viewport. Remembers that viewport for listener cleanup.
Nonempty anchors render in document order, including duplicate labels with unique
extension IDs. Subtitle buttons scroll to their anchors without editing text, moving the caret, or
writing history. Thin connecting lines express the tree. No nonempty anchors
means no outline or toggle. The desktop navigation name is localized;
subtitles keep their authored language.
A fixed header uses the toggle as the root of the subtitle tree, without
repeating the editor's document title. It shows ChevronLeft when expanded
and ListTree at the same position when collapsed. Localized Show/Hide outline tooltips, an accessible
name, expanded state, and controls association describe the action. The editor
supplies the persisted per-document preference and toggle callback. Collapse
hides navigation from keyboard/accessibility traversal and removes the resize
separator while retaining navigation scroll position and width scale.
The hook retains a width scale from 1 to 2 for the editor's lifetime. A separate
full-height right-edge separator uses pointer capture to resize the column and
releases it on completion, cancellation, or capture loss. The localized outline
name also labels this keyboard-focusable control; arrows adjust by 10%, and
Home/End select 100%/200%. Width is not persisted to document or settings storage.
Pointer resizing focuses the separator without a rectangular outline; keyboard
focus is indicated by a stronger divider line.
Navigation IDs are discarded by Markdown serialization.
The shared update guard compares document structure excluding heading navigation
IDs, so their assignment is never an authored edit, even for noncanonical saved
Markdown. Actual text, marks, and heading-type changes still save normally.
