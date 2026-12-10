# Tooltip

## What

Provides delayed accessible tooltip primitives.

## Why

Icon-only controls need concise labels without persistent interface text.

## How

It wraps Radix tooltip provider, root, trigger, portal, content, and arrow styling.
Consumers share the rounded foreground surface, background-colored label, and
arrow. Slot attributes identify content and arrow elements for consumers and tests.
Imports react-tooltip directly. Native Tailwind `data-state` variants preserve
the opening, delayed-opening, and closing animation rules.
