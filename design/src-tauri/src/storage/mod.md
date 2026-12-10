# Storage

## What

Owns SQLite access and application filesystem locations.

## Why

Persistence infrastructure is shared by domains but should not be confused
with their business rules.

## How

The module exposes internal database and path helpers while preserving the
existing on-disk layout. Its ordering initializer establishes sidebar positions
once during schema setup; document-domain commands own subsequent order changes.
