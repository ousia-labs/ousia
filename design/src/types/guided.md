# Guided Revision Contracts

## What

Defines Guided messages, proposals, paragraph edits and moves, and revision actions.

## Why

Conversation review and backend persistence must agree on exact proposal and document shapes.

## How

It models source-bound edits and citations, semantic moves, proposal status,
conversation state, and authoritative document revisions.
Each pending title or paragraph edit is a separate proposal. Units from the same
turn share `messageId`; dependent moves can share one unit. Each kept proposal's
before/after revisions describe its actual individual application.
