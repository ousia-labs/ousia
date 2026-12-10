# Google Drive Device Sync

## Purpose

Ousia can use a user's Google Drive for optional backup and device sync without
requiring an Ousia cloud account or making network access necessary for normal
editing.

SQLite remains the local working store. Ousia synchronizes logical document
records rather than copying the SQLite database between devices.

## User Control

Drive sync is disabled until the user connects an account and chooses a mode:

```text
off
on demand
automatic every selected interval
```

Automatic mode batches local changes and polls Drive for remote revisions at
the selected interval. It may also sync when Ousia starts or returns to the
foreground. On-demand mode changes remote state only when the user invokes
Sync.

The interface reports whether content is synced, pending, offline, or in
conflict. Editing and local persistence continue while Drive is unavailable.

## Synced State

An Ousia document sync record contains:

- document content and stable document identity
- analysis snapshots and feedback state
- document and feedback conversations
- revision identifiers, content hashes, and deletion markers

Models, inference runtimes, credentials, caches, and machine-specific paths do
not sync. OAuth credentials remain in each device's operating-system credential
store.

## Drive Storage

User documents are stored as portable Ousia document packages in a visible
Drive location so the user retains access to and control of them. Drive's
hidden application-data folder may hold sync cursors, device identities, and
other Ousia-specific coordination state.

Ousia requests access only to files selected by the user or created by Ousia.
Connecting Drive does not grant general access to the user's Drive.

## Synchronization

Each device writes locally first. A sync operation:

1. reads the last known remote revision
2. uploads batched local changes
3. downloads newer remote records
4. updates local SQLite after validation

When local and remote content changed from the same base revision, Ousia keeps
both versions and asks the user to resolve the conflict. It does not silently
overwrite either version. Finer-grained merging can be added only where Ousia
can preserve document, anchor, and conversation identity reliably.

## Google Docs Boundary

Device sync and Google Docs interoperability are separate features. Device
sync preserves complete Ousia documents. A linked Google Doc exchanges document
content and records its Drive file and remote revision, while Ousia-specific
analysis remains in the associated Ousia record.

Initial Google Docs updates are explicit import, pull, and export operations.
Live collaborative synchronization is outside this design because it requires
concurrent-edit reconciliation and a continuously reachable notification
service.
