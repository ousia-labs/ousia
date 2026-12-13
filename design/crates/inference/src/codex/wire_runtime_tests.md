# Built-in Provider Transport Fixture

## What

Opt-in wire coverage of bundled models, including GPT-6.3 Astra and GPT-6.2
Astra and Sol, on the pinned 0.177.4 runtime.

## Why

A custom provider or successful picker cannot prove that built-in inference uses
the correct build identity and advertised transports.

## How

Uses the release's actual model capabilities, including native Code Mode and collaboration metadata. Lite requests may declare native computation and collaboration. Both initial and incremental requests are checked for the retained shell and web exclusions. Incremental WebSocket requests retain Codex's native delta behavior.

Checks the Lite indicator in HTTP headers and WebSocket per-message client metadata, matching upstream's transport-specific contract rather than requiring a flag on the reusable WebSocket handshake.

Synthetic external ChatGPT auth and loopback endpoints retain the built-in
OpenAI provider. The fixture captures catalog version, HTTP/WebSocket headers,
compressed HTTP bodies, model/effort, and Responses Lite input. It exercises
text/schema output, HTTP fallback, saved selection, and restart/resume history.
No real credentials or remote inference are used; this does not verify account
entitlement or on-device behavior.

A synthetic incomplete response verifies exactly one terminal error notification
with the upstream error message, token usage, and `willRetry` false.
