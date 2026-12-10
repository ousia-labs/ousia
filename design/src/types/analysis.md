# Analysis Contracts

## What

Defines frontend contracts for snapshots, feedback, anchors, graph views, conversations, and progress.

## Why

Services, stores, and components need one shared representation of backend analysis data.

## How

It models analysis layers and kinds, text-level source grounding,
document-level cause feedback, perspective epochs, conversation context,
revision-bound paragraph references, inference provenance, and public snapshot
payloads.
It owns the verification-mode union used by argument and missing-premise feedback.
Cause-lens and recommended-lens contracts live here alongside snapshot feedback.
Snapshots expose `sourceTitle` beside `sourceText` for live source comparison.
`overviewReferences` optionally carries source-bound links for overview prose.
`overviewRevealed` carries persisted first-opening state; omission means unseen.

Progress describes analysis work only; no local-model loading stage is exposed.
