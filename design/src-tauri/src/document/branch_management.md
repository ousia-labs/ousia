# Branch Management

## What

Deletes a selected child branch with its subtree.

## Why

Writers must remove branch directions without deleting unrelated branches.
Database and draft-file deletion must fail together.

## How

A structural lock serializes selection, creation, and deletion. Deletion rejects
roots, cancels work, locks subtree documents, collects provider threads, and
deletes descendants first in one transaction. A removed active branch falls
back to the selected subtree's surviving parent.

Only UUID document directories can be staged. Files are moved aside before the
database commit and restored on failure; successful deletion removes staged
files. Tests cover root protection, selection, cascades, and rollback of
database records and files.
