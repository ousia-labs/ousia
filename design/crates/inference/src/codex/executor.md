# Shared Turn Execution

## What

Disposable structured/text analysis turns and resumable conversations.

## Why

Keep history injection, schema output, cancellation, and recovery consistent across analysis and conversations.

## How

Starts contained threads, injects role-preserving history, and consumes notifications. Analysis threads are temporarily persisted in the private Codex home, then deleted through upstream on success, failure, or cancellation; deletion stops the full child tree. Upstream cannot delete ephemeral threads. Cleanup errors are reported without hiding the original turn failure. Resumes by thread ID, detects divergent client message IDs, and rebuilds from canonical host history. Cancellation interrupts and waits for completion. Failed turns discard the current thread, not the prior-cycle binding awaiting replacement publication. Managed requests map the provider-neutral contract to Codex; output budgets cannot be forwarded through turn/start.

History reads preserve Codex's opaque pagination cursor through the current
typed cursor API, request complete item output, and retain canonical conversation
grouping.

Each executor captures a concrete model and reasoning ID. Every turn/start, including resumed conversations and repairs, uses that pair; workflow budgets do not override it. Model reroutes are reported as errors without changing the saved or captured selection.

The selected ID is exact at the Codex app-server boundary. Codex itself owns special-mode translation (Ultra/Persistent) and cache-preserving configuration updates; Ousia does not redefine their provider-wire semantics.

History matching reads user messages from the timed thread item's typed payload.
Lifecycle timestamps remain owned by Codex.
