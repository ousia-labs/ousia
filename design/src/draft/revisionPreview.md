# Revision Preview

## What

Renders pending paragraph revisions as editor overlays without changing the draft.

## Why

Writers need to inspect proposed text and paragraph moves against the actual document before keeping them.

## How

The ProseMirror plugin displays all review units from one assistant turn. Each
edit has an independent original/proposed display and shared three-icon controls
mounted with TipTap's React renderer and destroyed with its widget. Additions
use the shared neutral grey without word pills or a surrounding card.
Source matching parses Markdown with the editor schema, including formatted
and empty paragraphs. Top-level lists participate as single revision passages,
including empty lists, so following paragraph IDs are not shifted or omitted.
Mutations are disabled during replacement analysis.
Dependent moves retain one shared decision and comparison control.
Replacement and move widgets identify their resolved source block index for
paragraph-reference navigation, in either comparison view. Their text body is
marked separately from controls for the shared reference highlight. Insertions
have no source alias. Widget keys include the actual source index so navigation
remains correct when preceding document blocks change.
