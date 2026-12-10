# Selection Toolbar Styles

## What

Compact neutral styling with six distinguishable formatting controls.

## Why

Active/hover backgrounds must belong to individual buttons, not fill the popup.

## How

Uses existing desktop theme colors and the settings menu's subtle shadow
and neutral border. The outer radius follows settings' rounded-lg token, while
buttons follow rounded-md. Desktop buttons are 24 pixels with 16-pixel glyphs,
four-pixel gaps, and four-pixel outer padding. List controls use 16px icons.
Grey pressed/hover surfaces stay inset from the top and bottom; other buttons
and the outer background remain unchanged. B/I/U/T glyphs visually identify each
format. Keyboard focus remains visible. Coarse pointers retain 44-pixel buttons,
with the same shared surface, gaps, and padding.

A fixed portal layer accepts no outside pointer events; only the actual menu
accepts interaction. Body text, editor padding, and marker geometry are unchanged.
