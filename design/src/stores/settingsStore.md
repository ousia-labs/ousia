# Working Mode Store

## What

Tracks the active branch's self-discovery or Guided working mode.

## Why

Mode selection belongs to each branch and must remain synchronized with backend persistence.

## How

It optimistically guards mode changes, persists them through settings service, and updates matching branch metadata.
An in-flight change updates the displayed mode only while its document remains
active; switching documents cannot apply the previous branch's mode to the new one.
