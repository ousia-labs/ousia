# Class Utilities

## What

Provides the shared CSS class composition helper.

## Why

Tailwind consumers need deterministic conflict resolution when components extend base styles.

## How

It combines conditional classes with `clsx` and resolves Tailwind conflicts with `tailwind-merge`.
