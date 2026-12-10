# Conversation

## What

Provides the scrollable conversation viewport and jump-to-latest control.

## Why

Long agent histories need stable bottom-following behavior without forcing the reader away from older messages.

## How

It owns scroll position and bottom-following state with refs and ResizeObserver,
preserves the reader's position across viewport changes, exposes content and
empty-state slots, and shows a scroll control when needed. It has no dependency
on use-stick-to-bottom and contains no standalone demo.
