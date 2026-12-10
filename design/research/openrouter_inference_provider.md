# OpenRouter Inference Provider

## Purpose

OpenRouter could give Ousia access to additional hosted models without
replacing the embedded Codex app-server harness. It would be a separate
inference provider alongside ChatGPT subscription inference and the local
model.

OpenRouter use requires an OpenRouter API key and API credits. It cannot use a
person's ChatGPT subscription.

## Technical Fit

Codex supports custom model providers with a base URL, bearer authentication,
model identifier, optional headers, and the Responses wire protocol.
OpenRouter exposes a compatible Responses endpoint at
`https://openrouter.ai/api/v1/responses`.

Ousia does not currently expose this support. Its private Codex configuration
ignores user and project Codex configuration, disables API-key environment
authentication, starts threads without a custom model provider, and obtains
the selectable model catalog from the signed-in ChatGPT account.

OpenRouter support therefore requires an explicit Ousia integration rather
than a user-supplied Codex configuration file.

## Product Shape

OpenRouter should appear as its own inference provider. Selecting it requires:

- connecting an OpenRouter account through browser authorization
- selecting from a small Ousia-maintained set of compatible models
- seeing that usage is billed through OpenRouter
- understanding that content is sent to OpenRouter and its selected upstream
  model provider

Manually entering an OpenRouter API key may remain as a fallback, but it is not
the primary connection experience.

Do not expose OpenRouter's complete model catalog initially. Ousia depends on
stable streaming, structured workflow output, reasoning controls,
cancellation, and conversation continuation. Only models verified against
those behaviors should be selectable.

## Authentication

The default connection flow uses OpenRouter's browser-based OAuth PKCE path:

1. Ousia generates a verifier and S256 challenge and starts a one-shot loopback
   callback on an available port.
2. Ousia opens OpenRouter's authorization page in the user's browser.
3. The user signs in to OpenRouter and authorizes Ousia.
4. OpenRouter returns an authorization code to the loopback callback.
5. Ousia exchanges the code and verifier for a user-controlled OpenRouter API
   key.
6. Ousia stores the key in the operating-system credential store.

This flow does not require Ousia to ship a client secret. The callback must be
bound to the pending authorization attempt and reject reused, unexpected, or
expired responses.

OpenRouter supports localhost callbacks, but identifies them by host and port.
Using a public Ousia callback for branded attribution would require a secure
handoff from the website back to the desktop app and is a separate decision.

Signing out removes the key from Ousia and clears provider-specific runtime
state. OpenRouter's documented API-key deletion endpoint requires a management
key, so automatic server-side revocation must be verified separately. Until
then, Ousia should direct users to their OpenRouter account when they also want
to revoke the generated key. Manual key entry remains available for users who
prefer to create and control the credential themselves.

## Model Selection

Ousia sends an exact OpenRouter model identifier with every request. Browser
authorization does not select or constrain the model.

The initial model list is an Ousia-maintained allowlist of stable identifiers
that pass the compatibility suite. Do not use OpenRouter's automatic model
router, moving `latest` aliases, or cross-model fallbacks in the initial
integration. Those options reduce reproducibility and can change behavior or
cost without a deliberate Ousia release decision.

OpenRouter may route the selected model between infrastructure providers that
serve the same model. Ousia may permit this same-model fallback for
availability, subject to its privacy requirements. Where retention, location,
quality, or provider identity matters, Ousia must send an explicit provider
allowlist or ordering and disable unapproved fallbacks.

Every result records the requested model and the model and upstream provider
actually used. Ousia must surface an error rather than silently selecting a
different model outside the configured policy.

## Integration

The embedded app-server remains responsible for threads and turns. Ousia adds
an OpenRouter model-provider definition with the Responses wire protocol and
selects that provider and the chosen model when starting or resuming an
OpenRouter thread.

Ousia owns the model catalog presented in settings. Provider-specific model
and reasoning metadata must not be derived from the ChatGPT account catalog.
Existing workflow validation, bounded repair, provenance, conversation
isolation, and disabled-tool constraints remain unchanged.

The OpenRouter API key is read from the operating-system credential store only
when constructing authenticated requests. It must not be placed in SQLite,
frontend state, logs, environment files, or the repository.

## Privacy

OpenRouter changes the data path. Content may be processed by both OpenRouter
and the upstream provider serving the selected model. The privacy policy,
provider UI, App Review notes, and diagnostics audit must describe this path
before release.

Provider and model provenance must be stored with every analysis snapshot and
conversation response. Ousia must not silently reroute a request to a different
provider or model outside the routing behavior the user accepted.

## Validation Gate

Begin with a developer-only compatibility spike against a small set of models.
For each model, verify:

- browser authorization, cancellation, callback-port conflicts, and invalid
  callback responses
- Keychain persistence, sign-out, manual-key fallback, and server-side
  revocation behavior
- exact model selection, upstream-provider policy, and unavailable-model errors
- streamed text and structured workflow output
- supported reasoning-effort values
- request cancellation and timeout behavior
- ephemeral analysis threads and durable feedback threads
- restart, resume, and provider switching
- usage, rate-limit, routing, and upstream-provider errors
- deletion of credentials and provider-specific local state

OpenRouter's Responses endpoint is currently beta. Do not make it a supported
provider until the compatibility suite passes and the required API behavior is
stable enough for Ousia's release contract.
