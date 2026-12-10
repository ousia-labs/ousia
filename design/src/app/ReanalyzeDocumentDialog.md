# Reanalysis Confirmation

## What

Confirms analysis when the current document has not materially changed.

## Why

A repeated costly run should be intentional without blocking normal changed-document analysis.

## How

It uses the shared dialog primitives, focuses the safe action first, and invokes the supplied confirmation callback.
