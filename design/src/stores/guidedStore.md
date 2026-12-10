# Guided Revision Store

## What

Owns per-document Guided conversation, composer, request, proposal review, and revision state.

## Why

Background turns and document mutations must survive view changes without accepting stale results.

## How

It guards loads and runs with identifiers, coordinates the shared run lock, merges reveal state, and delegates turns and proposal actions to services.
Every state publication selects a pending review in the active epoch, including
after partial acceptance or rejection. Preparation responses cannot overwrite a
newer turn, and reopening does not clear a pending re-proposal.
