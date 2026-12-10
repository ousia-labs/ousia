# Conversation Turn Lease

## What

Process-wide per-document generation exclusion.

## Why

Prevent separate mode entry points from mutating the same provider thread concurrently.

## How

A short mutex-protected set issues an RAII lease or rejects a second send. The lease spans generation and publication without holding the mutex or a database lock across inference. Host analysis-job guards and snapshot checks coordinate reanalysis.
