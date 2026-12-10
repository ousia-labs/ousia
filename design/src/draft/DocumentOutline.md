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
extension IDs. The live document title is a clickable root that scrolls to the
beginning; an untitled fallback follows the document title convention. Subtitle
buttons scroll to their anchors without editing text, moving the caret, or
writing history. Thin connecting lines express the tree. There is no minimize
control. No anchors means no menu. The desktop navigation name is localized;
document titles keep their authored language. Controls have no tooltips.
The hook retains a width scale from 1 to 2 for the editor's lifetime. A separate
full-height right-edge separator uses pointer capture to resize the column and
releases it on completion, cancellation, or capture loss. The localized outline
name also labels this keyboard-focusable control; arrows adjust by 10%, and
Home/End select 100%/200%. Width is not persisted to document or settings storage.
Navigation IDs are discarded by Markdown serialization.
The standalone fallback is Untitled document; the app supplies its localized title placeholder.
The shared update guard compares document structure excluding heading navigation
IDs, so their assignment is never an authored edit, even for noncanonical saved
Markdown. Actual text, marks, and heading-type changes still save normally.
