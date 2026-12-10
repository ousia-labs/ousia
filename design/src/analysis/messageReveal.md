# Message Reveal Planning

## What

Determines which assistant message should receive a typing reveal.

## Why

Only the newest unseen response should animate, while existing history remains immediately readable.

## How

It compares message order with persisted reveal identifiers and returns the single eligible message plus reveal bookkeeping.
