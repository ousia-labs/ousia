# Document Outline Styling

## What

Borderless tree navigation for the document editor.

## Why

Keep navigation distinguishable and consistent with settings without covering text.

## How

Desktop uses a real grid column with base width `min(9rem, 20%)`, scaled from
100% to 200% by the editor's outline width preference. Navigation has 20px left
padding and an 8px right gutter for the resize handle beside the writing column.
That column is always reserved at its selected width, including
loading and documents without subtitles, so adding/removing navigation never
changes writing position or width. Writing explicitly occupies the second grid
column; an absent outline leaves the first column empty. Navigation starts at the full workspace's top
edge, before the writing header, fills the available height, and scrolls on its
own with hidden native scrollbars. Wheel, trackpad, and focus scrolling remain
available. The resize separator stays outside the scrolling content and reveals
a neutral divider on hover, focus, or drag, with a visible keyboard focus ring.
The writing column owns the responsive title container. Root and subtitle
titles wrap within their column, including unbroken text. A slightly stronger
root, quiet subtitle text, and thin first-line connectors form a borderless tree.
Hover/active states change text color, not background. Coarse-pointer devices
retain accessible 44-pixel touch targets.
No outer box, shadow, minimize button, absolute overlay, or simulated body lane.
