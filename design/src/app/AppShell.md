# Application Shell

## What

Lays out the sidebar, document surface, and optional workspace panel.

## Why

The writing workspace needs stable responsive columns and native-window drag regions.

## How

It switches between expanded and collapsed navigation, preserves content headers, and animates the fixed sidebar-width transition.
The collapsed rail is 88 pixels wide to leave room for the native macOS window
controls; expanded navigation remains 320 pixels wide.
Collapsed Settings, New document, and Show sidebar controls use the shared tooltip
style to their right, with localized labels, a 400 ms delay, and 6-pixel offset.
The collapsed plus uses the same empty-workspace pulse as the expanded sidebar.
Enabled controls use the shared neutral hover background.
