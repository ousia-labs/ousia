# Global Styles

## What

Defines the frontend's global design tokens, layout rules, animations, and component-level utility classes.

## Why

The desktop surfaces need one consistent visual system and stable geometry across features.

## How

It layers Tailwind with CSS variables and named classes used by the shell,
editor, feedback markers, analysis controls, revision previews, and transient
paragraph-reference highlights.
Tailwind and tw-animate-css supply utilities and animation keyframes. Component
states use native Tailwind attribute variants; no generator stylesheet is imported.
Editor web and action links use neutral underlines and pointer cursors, with
stronger underlines on hover and an outline for keyboard focus. Link styling
does not change the surrounding text's weight, size, or layout.
Reference highlights use the very light secondary background and a matching
small outer shadow without changing layout. They remain visible until
dismissed rather than fading on a timer.
Chat uses the width of the shared content container and never exceeds half of
it. It remains beside the editor rather than becoming an overlay at a window
breakpoint. Editor container queries use the writing column, excluding the
outline, to remove inner title padding when actual writing space is narrow.
They retain the small left writing inset and right feedback gutter rather than
restoring a symmetric outer gutter beside the outline.
The editor scroll wrapper and content use a flex column to fill available body
height without forcing overflow below a short draft.
Title frames containing document-feedback controls reduce their bottom padding
so the compact toolbar uses the existing title-to-body gap.
Analysis commands fit their label with compact padding and a 44-pixel click
target. Explicit grid tracks reserve the ring and connector on the left;
the label wraps only when constrained. Only the visible progress/cancel text
determines the outline size; the button component animates layout changes. A single midpoint
connector meets the label outline; only these strokes are slightly
blurred. The outline and connector share the same hover grey as the label fill
on hover, focus, and press, so the outline blends into the filled label. A
separate keyboard-focus indicator remains visible. Disabled buttons do not
react. Connector and label outline are normally 1px thick with a 0.35px blur.
On hover, focus, and press, only the connector grows to 2px with a 0.7px blur
over 160ms. Reduced-motion preferences disable these transitions.
The empty workspace ring scales with the window from 8 to 14 rem and shrinks
to fit narrow panes. A radial mask keeps the center transparent.
In an empty workspace, the sidebar plus grows from 18 to 20 px and back over
two seconds as opacity shifts between 80% and 100%. The button stays fixed.
Hover and keyboard focus pause the pulse. Reduced motion keeps the icon still.
The analysis ring center uses the inherited `--color-bg-primary`, matching the document
or analysis surface without changing fill on hover, focus, or press.
Conversation response controls use a separate 20 px gradient ring with a
transparent center. Its 4.8-second breathing cycle changes scale (0.91–1.03)
and opacity (0.76–1) inside a fixed box. Cancel hover or keyboard focus pauses
and hides it while revealing a stop square. Reduced motion leaves a static
ring. The analysis-command rotation remains separate.
The document command is compact and right-aligned without reserved label space.
Neutral controls share `--color-control-hover` (#e3e3e5), the opaque equivalent
of the sidebar's dark 8% overlay on its navigation background. The same solid
colour keeps analysis strokes and fill blended without doubled transparency.
Sidebar rows and label buttons retain the default resting/hover cursor.
Eligible pressed rows show grabbing immediately, excluding disabled rows and
menu/expansion controls. Dnd-kit applies grabbing globally during dragging and
restores it when dragging ends; no hover-only drag cursor or grip is added.
