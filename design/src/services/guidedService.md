# Guided Revision Service

## What

Defines IPC operations for Guided conversation and revision proposals.

## Why

Guided state should not depend directly on backend command names or payload shapes.

## How

It loads or starts epochs, submits and cancels turns, records reveal state, and applies keep, reject, or undo actions.
