# Conversation Run Store

## What

Arbitrates one active feedback or Guided turn per document.

## Why

Parallel agent turns against one idea could race shared context and revision state.

## How

It atomically claims a document for a request and releases only the matching request identifier.
