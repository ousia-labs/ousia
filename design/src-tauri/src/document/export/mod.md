# Document Export

## What

Exports the current document as Markdown, DOCX, or PDF.

## Why

Writers need clean files derived from the document itself rather than analysis
UI state.

## How

It loads title and body, chooses a destination, sanitizes filenames, delegates
format rendering, and replaces the destination atomically.
Untitled or unusable filenames fall back to Document followed by the stored number.
