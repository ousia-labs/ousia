# Selection Formatting

## What

A document editor popup for bold, italic, underline, subtitles, and lists.

## Why

Make inline formatting accessible while keeping the writing surface plain.

## How

Uses Tiptap React BubbleMenu above nonempty editable text selections. Each
localized button reports its own pressed state: any selected mark activates it,
including mixed ranges; clicking removes that format, otherwise adds it. Subtitle
is a level-two heading and applies to whole selected blocks. Any selected heading
activates T; clicking converts selected blocks to paragraphs. Inline bold stays
independent of heading weight. Other marks and text are preserved. Applying a command collapses to
the selection's end and focuses the editor, closing the popup. Escape closes it
without formatting. Keyboard shortcuts, undo, and Markdown saves remain available.
Buttons retain localized accessible names and use the shared Radix tooltips,
with the same localized label, 400ms hover delay, six-pixel spacing, rounded dark
surface, light text, and arrow as other icon controls. Keyboard focus also shows
the label; clicking dismisses it with the popup. Native title attributes are absent.
Labels are noninteractive, so moving between adjacent buttons immediately closes
the previous tooltip rather than reserving a hover corridor over its neighbors.
Bullet/numbered controls use native Tiptap list commands and pressed states.
They act on whole selected blocks, switch types, or lift items back to paragraphs.
List icons and native shortcuts distinguish the two actions. Commands collapse
the resulting transaction's selection, not the old pre-formatting position;
inline marks, links, and other blocks remain intact.
Availability validates the native parent-list type-switch path without dispatch;
Tiptap's dry-run toggle otherwise falls through to an invalid nested-wrap check.
The actual edits still use native list commands.

Initializes after its dedicated body portal and Radix scroll viewport are ready. Viewport collision handling keeps it
reachable; the dedicated portal scopes blur handling and avoids editor clipping.
Pointer presses preserve selection during the action. The editor unmounts the control
while loading or read-only; unavailable formatting is disabled. Whitespace and
code-block selections do not show the popup.
