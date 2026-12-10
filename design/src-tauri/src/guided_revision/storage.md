# Guided Revision Storage

## What

Persists Guided UI history and atomic document edits.

## Why

SQLite state and draft files must recover consistently after interrupted revision application.

## How

Writes a small operation journal, replaces the draft atomically, updates conversation storage, and repairs incomplete operations on load. UI records come from app-core. Cycle-wide model history and binding use the separate conversation adapter; no per-Guided provider binding is read or written.
