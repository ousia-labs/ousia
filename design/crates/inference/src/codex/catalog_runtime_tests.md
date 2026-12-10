# Catalog Wire Fixture

## What

Opt-in local app-server catalog and response capture.

## Why

Verify discovery and built-in inference use the same actual 0.172.0 release version,
and preserve operation-level selection.

## How

Synthetic external auth and loopback endpoints exercise startup/restart, paginated and concurrent reads, Codex ETag refresh, account changes, cached/bundled fallback, and captured model/depth across stages. No account credentials or paid inference are used. The fixture cannot establish live entitlement.

Only endpoints are overridden. The built-in provider keeps its version/auth
headers and compressed HTTP transport. The fixture rejects mismatched catalog,
provider-header, or user-agent versions; the old catalog-only override failed
this regression.

Request assertions distinguish Ousia's exact turn/start effort from Codex's native mode normalization: Ultra resolves to a model-specific depth, while custom advertised IDs pass through. The fixture uses ephemeral synthetic external auth to avoid live OAuth refresh.
