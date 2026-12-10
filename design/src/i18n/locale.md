# Locale Resolution

## What

Defines supported UI locales and normalizes language inputs.

## Why

Browser and persisted language values need deterministic fallback behavior.

## How

It validates supported identifiers, reduces regional tags to their base language, and defaults unsupported values to English.
