# Native Mac Import Bar

## What

Centered cancel/accept icons over a frosted bottom strip.

## Why

Public AppKit blurs native website content without private transparent-webview
APIs, screenshot copies, or controls injected into remote pages.

## How

Target-specific objc2 bindings own a layer-backed NSVisualEffectView with
Titlebar material and WithinWindow blending. Two 36-point image-only NSButtons
use AppKit cross/checkmark templates with a 10-point gap. Titles stay empty
because setting one makes AppKit leave image-only mode; translated accessibility
names and tooltips carry labels/progress instead.
A wrapping error label shares the strip. Fixed Accept/Cancel intents go only
to the trusted React controller, which starts capture or cancels. A bounded
presentation command supplies labels, enabled state, and errors.
The bar stays above native sibling views and follows parent width. Objects and
the action target remain main-thread-local and release on close/failed creation.
A hidden debug-only probe checks geometry, blur settings, icon-only mode,
accessibility, sibling ordering, and the real accept action. It is not IPC.
