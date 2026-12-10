# Message

## What

Provides role-aware message layout and rendered response content.

## Why

User and assistant turns need consistent alignment, typography, and streaming presentation.

## How

`Message` and `MessageContent` provide layout using the app's conversation roles.
`MessageResponse` memoizes Streamdown Markdown rendering. These are the only
message primitives; actions belong to their owning conversation panels.
