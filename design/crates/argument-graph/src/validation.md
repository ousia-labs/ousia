# Graph Validation Errors

## What

Defines the failures produced by structural argument graph validation.

## Why

Specific errors let callers reject malformed model output and request focused
repairs instead of accepting partial corruption.

## How

The error enum covers identities, node content, source grounding, topology,
major claims, and scheme connectivity, with stable human-readable messages.
