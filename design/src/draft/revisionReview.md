# Revision Review Selection

## What

Selects pending review units from the active analysis epoch.

## Why

A new proposal must remain visible after reopening or deciding another paragraph.

## How

Pending and stale records are filtered by epoch and grouped by assistant message.
An unavailable review ID falls back to the latest remaining proposal. Completed
and superseded records remain historical rather than visible review targets.
