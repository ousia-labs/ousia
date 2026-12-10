# Paragraph Reference Highlight

## What

Transient, click-dismissed backgrounds for paragraphs targeted by a reference.

## Why

Reference activation must remain visible even when the paragraph is already in
view, without changing the draft or editor selection.

## How

A ProseMirror plugin stores node decorations for resolved paragraph indices.
They survive selection and layout updates, but clear on document edits or
replacement. A document capture-phase click listener clears old highlights
before a reference handler can set new targets. Destruction removes the listener.
Highlight transactions stay out of undo history and saved content.
The plugin view also applies the same background to revision-preview text using
its resolved source block index. It updates classes without replacing preview
widgets, so dismissing a highlight cannot interrupt review-button clicks.
Navigation prefers that visible source preview over the hidden original node,
and resolves the scroll target from the current view after highlighting.
