# Revision Move Positions

## What

Calculates paragraph positions for semantic move proposals.

## Why

Moved paragraphs need stable arrows and placement without being represented as delete-and-insert edits.

## How

It parses Markdown paragraphs, resolves move identities, and maps before and after block positions.
