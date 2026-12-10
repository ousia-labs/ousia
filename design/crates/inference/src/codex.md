# Embedded Codex Runtime

## What

One lazy in-process app-server for the desktop app and one canonical optional model/reasoning selection.

## Why

Share account, thread, catalog, and execution behavior without a separate hosted service.

## How

Uses a private app-data home, contained workspace/config, serialized startup, RPC/events, and bounded shutdown. Release builds use the OS credential store; debug builds retain the private development file store. There is no alternate native credential constructor. Account status polling does not read the catalog. The app persists a validated pair before publishing it; executors capture that pair once and revalidate it against Codex before work.

Uses the pristine official Codex 0.172.0 runtime. Internal tools run upstream; unsupported client-side tool and interactive requests receive an immediate RPC error. Startup uses upstream execution
runtime options; catalog/cache identity, built-in provider headers, and the
user-agent all derive from its package version. Initialization still identifies
Ousia and its own app version. It does not advertise a managed human-approval UI;
unsupported interactive requests are rejected. No model aliases or catalog-only
version override.
