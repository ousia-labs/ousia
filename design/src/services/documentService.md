# Document Service

## What

Defines document, branch, draft, and export IPC operations.

## Why

Document UI and state need one typed boundary around persisted backend behavior.

## How

It wraps list, create, branch, revision read, atomic save, copy, and export
commands. Document titles save together with revision-aware draft changes;
branch labels have a dedicated rename command.
Branch creation supplies a main-item source; the backend rejects
child sources. Child deletion returns removed IDs and surviving selection.
Whole-idea deletion remains a separate operation.
Sidebar ordering submits a complete scoped ID list and nullable parent ID;
backend membership validation and atomic writes remain authoritative.
