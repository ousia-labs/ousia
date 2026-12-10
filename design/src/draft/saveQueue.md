# Draft Save Queue

## What

Serializes asynchronous draft saves.

## Why

Fast editing must not let an older request overwrite a newer title or body.

## How

It coalesces pending values, runs one save at a time, exposes flush state, and reports only the latest successful version.
