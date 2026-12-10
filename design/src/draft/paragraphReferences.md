# Paragraph References

## What

Resolves stored conversation citations to paragraphs in the current editor.

## Why

Paragraph numbers change as authors edit. A citation must follow unchanged,
moved text without jumping to unrelated content.

## How

It converts only persisted `ousia-ref` links into dedicated inline controls.
Ordinal labels fall back to a concise sentence from the captured source while
descriptive labels remain intact. Resolution compares rendered paragraph text,
checks the captured index, and accepts one unique moved match. Ambiguous,
edited, or deleted targets make the complete reference unavailable.
