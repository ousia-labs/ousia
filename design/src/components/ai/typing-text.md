# Typing Text

## What

Reveals text incrementally and reports reveal lifecycle events.

## Why

Only newly seen assistant content should animate while persistence remains independent of animation.

## How

It schedules character progression, respects completion callbacks, and renders
the revealed prefix with an optional cursor. It converts only validated
`ousia-ref` links into keyboard-accessible inline anchors, leaving Streamdown's
normal web-link safety intact, and dispatches their stored paragraph references.
Internal ordinal labels are replaced with source-derived descriptions before
rendering. Anchors wrap within the surrounding prose instead of forming atomic
button boxes. Activation prevents native fragment navigation and is disabled
during reveal.
