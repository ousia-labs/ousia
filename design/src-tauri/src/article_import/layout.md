# Article Import Native Layout

## What

Full-window website with centered bottom import controls.

## Why

Controls must not shrink the article, and CSS cannot blur native sibling views.

## How

The website always fills the window. Controls cover a 72-point bottom strip,
growing upward to 120 for errors without resizing the website.
macOS hides the controller webview and uses a topmost native blur bar; other
platforms show the opaque trusted control strip. There is no review layout.
Resize/scale changes use logical coordinates. Session locks are released before
native calls. Unit tests cover full width, bottom alignment, scale, and errors.
