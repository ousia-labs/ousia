# ChatGPT Inference Without Embedded Codex

Investigated 16 November 2026. Research only; the active backend is unchanged.

## Finding

A direct shared Rust backend is technically plausible for Ousia's analysis and
conversation workflow. Current official documentation describes authorized
ChatGPT-plan access through the public Responses API without Codex. This is a
different authentication and endpoint contract from Ousia's old implementation.
[Models and inference](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference).

The documented integration is available for local open-source tools and personal
projects. Paid or remotely hosted apps must request access before offering it.
Ousia's intended distribution eligibility has not been established by this
investigation. Its original code is MIT-licensed; that license does not itself
establish access to an inference service.
[Usage policy and terms](https://developers.openai.com/cookbook/articles/sign-in-with-chatgpt#usage-policy-and-terms).

## Repository evidence

Ousia already has no separate Codex executable in its desktop bundle. The large
runtime is linked into the app through `crates/inference/Cargo.toml` and started
in-process by `crates/inference/src/codex.rs`. Desktop also registers Codex's
argument dispatch in `src-tauri/src/main.rs`. Removing that dependency means
replacing the embedded runtime, not just changing a binary launch command.

## Current documented direct route

Use the application's registered ChatGPT-plan grant with
`GET https://api.openai.com/v1/models` and
`POST https://api.openai.com/v1/responses`. The model endpoint is account-specific;
the public docs explicitly distinguish it from a potentially cached app-server
catalog. The direct route does not use ChatGPT's `backend-api` endpoint. Successful
stream publication waits for `response.completed`, including when failure occurs
after some text has arrived.
[Models and inference](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference).

Registration uses a persistent host ID and an issued per-account/workspace client
ID, fresh PKCE/state/nonce, ID-token signature/identity validation and the granted
`chatgpt.tokens.use.direct` permission. It needs no client secret. Existing Codex
credentials cannot simply be assumed to carry this grant. Reuse native browser
and secure-storage adapters where suitable, but implement the documented flow.
[Registration and sign-in](https://developers.openai.com/siwc/token-sharing-open-source/sign-in).

Keep account registrations distinct and serialize rotating-token refresh. Sign-out
must stop requests, clear local credentials and report unconfirmed remote
revocation when appropriate.
[Accounts and sessions](https://developers.openai.com/siwc/token-sharing-open-source/profiles-and-sessions).

For HTTP, set `store: false` and `stream: true`; send the required context in the
input array. Do not rely on `previous_response_id` or the Conversations API for
persistence. The preview also excludes `max_output_tokens`, so Ousia's existing
request field cannot be copied directly onto the wire. Test model/reasoning and
JSON-schema behavior through this grant before moving production analysis.
[Preview limitations](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations).

## What Ousia would retain and replace

Keep `crates/app-core`, the analysis pipeline, schema validation and bounded
repair, edit proposals, paragraph links, versioned-text deduplication, cancellation
publication gates and one conversation cycle per analysis. The UI should continue
to receive one shared catalog and explicit reasoning choices.

Replace the Codex-specific part of `crates/inference` with shared authentication,
model discovery, HTTP/SSE execution and a persisted model-context representation.
Remove the Codex dependency graph and startup hooks only after the replacement is
verified. Do not introduce two permanent backends or restore old compatibility
code. Evaluate which upstream execution capabilities the replacement must retain
against the application's current runtime configuration.

Canonical application dialogue already lives in app-core's `Cycle`. However,
Codex currently owns effective model history, compaction and resume. A replacement
must preserve relevant response/compaction items, distinguish complete from partial
turns, and commit context atomically with the application exchange. Replay the
required input on each HTTP request while keeping each text version represented
once within that input. New analyses still start fresh grounding.

## Compaction and validation gates

The general Responses API supports server-triggered compaction through
`context_management`, or explicit `/responses/compact` calls. Both return opaque
context items the client must preserve; standalone compact output must be used as
the complete returned window. This can avoid inventing a prose-summary scheme.
[Compaction guide](https://developers.openai.com/api/docs/guides/compaction).

The Sign in with ChatGPT pages reviewed here do not explicitly establish either
compaction mode's availability for this grant. Verify that with an eligible
account rather than assuming general API documentation proves entitlement.
Test the 127.0.0.1 loopback registration on each supported desktop platform.

Before replacing the active backend, a focused experiment should establish:

1. Intended distribution access, registration, refresh, logout and secure storage.
2. Live model/effort discovery, schema output and all terminal stream/error cases.
3. A long document and conversation through compaction, restart, edits and a fresh
   analysis cycle, preserving source grounding and publication consistency.
4. Native desktop builds without Codex, followed by user-led platform checks.

Expected benefits are a smaller dependency graph, simpler builds and less unused
agent machinery. These are architectural expectations, not measured bundle-size
or response-speed improvements. No authenticated requests were made for this
investigation. The recommended next step is the bounded experiment above, not a
revert to the historical direct backend.
