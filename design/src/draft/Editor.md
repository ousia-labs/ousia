# Document Editor

## What

Owns rich-text editing for the active Markdown draft.

## Why

Writers need a plain document surface while saves, markers, and revisions remain structurally reliable.

## How

The empty workspace invites the user to bring a text they want to understand
better. Write or paste text and Import an article call the existing creation
dialog in its respective mode, using shared button styles.

It configures TipTap, converts Markdown at the boundary, queues saves, tracks
title and body revisions, and installs feedback spacing and revision-preview
plugins. Successful saves update document state; source comparison against the
selected snapshot determines analysis freshness. A fixed title-area row holds
whole-document feedback; the right body gutter holds paragraph markers.
Title/body frames grow with the writing column
up to a shared 62rem cap, then split surplus width evenly between left and right
automatic margins. Below the cap, a 24px inset keeps prose close to the reserved
outline column. The main title remains centered over the prose area; the
56px/64px right gutter still reserves space for feedback markers.
Editable body selections use the shared SelectionToolbar for bold, italic,
underline, subtitle, bullet lists, and numbered lists, with localized names/tooltips
and independent pressed states. StarterKit's native list schema/commands remain
enabled; list Markdown and marker/item spacing remain consistent.
Enables level-two heading subtitles and the shared TableOfContents integration;
applying formatting closes the popup. A borderless subtitle outline occupies
a dedicated full-height left column when subtitles exist. This column remains
reserved without subtitles and during loading, keeping text geometry stable
as the first subtitle is added or the last one removed. A document's saved
collapsed preference reduces it to a 4rem strip instead. The writing column
receives the space remaining after the outline's adjustable width, controlled by
the hook's scale through a CSS custom property. The outline can expand to twice
its base width without overlapping the prose; the selected width survives
document changes within the editor's lifetime. The writing column contains the
supplied analysis header/top inset, editable title, and body viewport;
navigation therefore starts at the full workspace's top left, not below the header.
The outline does not repeat the document title. Subtitles wrap within their
column beneath a chevron root that collapses or expands the outline without changing the
draft, caret, or width preference. It appears only with nonempty subtitles and
uses the workspace store's per-document preference, including after app restart.
Navigation and the toggle remain available read-only.
Navigation-only ID assignment does not mark unchanged Markdown dirty.
The selection popup is absent during loading and document mutations; title and branch-label
fields remain plain text. Formatting uses existing Markdown saves and undo.
The editor remains writable during analysis. Its source-reading bridge includes
pending title/body edits and preserves the original saved title representation
until it actually changes. Cancelling a title edit notifies source consumers;
reading for an overview notice never writes the draft or changes selection.
Authoritative content loads are excluded from undo history so an immediate first
edit cannot group with loading and erase the loaded source on undo.
Cause feedback does not enter anchor tracking.
Internal document links are accepted by TipTap and intercepted before normal
link navigation. The workspace handles typed actions; selecting linked text
remains an editing operation. Web links retain their existing behavior.
Validated conversation references normalize captured Markdown to rendered
paragraph text and scroll without moving the cursor. Resolved targets receive
light grey decorations until the next click, document edit, or replacement,
including when scrolling does not move the viewport.
During revision review, navigation targets the visible replacement or move
preview for the matched source paragraph. Comparison state and source matching
remain unchanged; inserted suggestions do not replace their anchor paragraph.
Its inline-size container lets title padding adapt to the actual editor column,
including when chat is open, without changing marker gutters or text size.
The body fills its actual scroll viewport and grows with content, rather than
using a window-height minimum. Blank body space remains editable. Title spacing
is layout padding, with a 32-pixel bottom inset without controls or an 8-pixel
inset below the document-feedback row, independent of document content.
Revision review shows the active turn's pending title and paragraph proposals
together, with independent comparison state. It scrolls once per proposal turn,
not after each partial decision; preview keys include the rebased source revision.
