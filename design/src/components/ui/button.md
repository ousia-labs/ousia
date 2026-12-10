# Button

## What

Provides the shared button primitive and visual variants.

## Why

Commands across the interface need consistent states, sizing, and accessible native behavior.

## How

It uses class variants for visual style and size and supports Radix slot composition.
Slot composition imports the dedicated react-slot package directly.
Each button owns its rounding; there is no separate grouped-button primitive.
Outline, secondary, and ghost variants use the shared neutral hover background
in the light theme; primary, destructive, and dark-theme treatments stay distinct.
