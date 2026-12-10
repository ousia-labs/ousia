# Dialog

## What

Provides modal dialog composition and shared overlay behavior.

## Why

Confirmations and settings need one accessible focus-trapped modal foundation.

## How

It wraps Radix dialog parts with portal, overlay, content, close, header, footer, title, and description styling.
Imports react-dialog directly. Native Tailwind `data-state` variants drive
opening and closing animations while Radix owns focus trapping and dismissal.
