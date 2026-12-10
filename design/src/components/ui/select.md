# Select

## What

Provides the shared single-choice selector.

## Why

Settings choices need accessible keyboard behavior and consistent menu geometry.

## How

It wraps Radix select trigger, value, portal content, groups, items, labels, separators, and scroll controls.
The shared Tailwind theme supplies its spacing, colors, and focus treatment.
Imports react-select directly. State animations and disabled choices use
native Tailwind variants for Radix's `data-state` and `data-disabled` attributes.
