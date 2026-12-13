# Document Outline Styling

## What

Borderless tree navigation for the document editor.

## Why

Keep navigation distinguishable and consistent with settings without covering text.

## How

Desktop uses a real grid column with base width `clamp(7rem, 20%, 9rem)`, scaled from
100% to 200% by the editor's outline width preference. Navigation has 30px left
padding and an 8px right gutter for the resize handle beside the writing column.
An expanded column reserves its selected width, including loading and documents
without subtitles. A collapsed column reserves only a 4rem toggle strip, giving
the remaining space to writing. Subtitle changes retain the selected layout.
Writing explicitly occupies the second grid column; an absent outline leaves
the first column empty. The column starts at the full workspace's top edge.
Its header contains only the 44px toggle, which retains its position when
collapsed. A short stem joins the expanded chevron to the subtitle tree below.
The minimum expanded width leaves room for subtitles beside the analysis panel.
The toggle uses a muted 18px icon, shared control radius, hover background, and focus ring.
The subtitle tree fills the remaining height with
hidden native scrollbars. Wheel, trackpad, and focus scrolling remain
available. The resize separator stays outside the scrolling content and reveals
a neutral divider on hover, focus, or drag. Keyboard focus strengthens the single
divider instead of drawing a rectangle around the handle.
The writing column owns the responsive title container. Subtitle labels wrap
within their column, including unbroken text. Quiet subtitle text and thin
first-line connectors form a borderless tree rooted at the chevron.
Hover/active states change text color, not background. Coarse-pointer devices
retain accessible 44-pixel touch targets.
Collapse/expansion transitions the grid width using the editor's short duration;
pointer resizing stays immediate. Reduced motion disables the width and button
transitions. No outer box, shadow, absolute overlay, or simulated body lane.
