# Authenticated Catalog Check

## What

An ignored, explicit check that normal shared-backend discovery advertises
GPT-6.3 Astra, GPT-6.2 Astra and GPT-6.2 Sol.

## Why

Synthetic catalog fixtures cannot establish live account visibility after a
runtime upgrade.

## How

`OUSIA_CATALOG_AUTH_FILE` identifies an existing auth file. The check reads its
access token into in-memory external auth for a temporary private Codex home,
calls the normal catalog method, prints model IDs/counts only, then shuts down
and removes the temporary home. It does not refresh or copy credentials, change
user settings, open the user's thread database, or perform inference. Run this
test separately from the ignored loopback fixtures; it requires network access.
