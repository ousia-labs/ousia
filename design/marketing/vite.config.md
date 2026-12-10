# Marketing Build Configuration

## What

Configures local development and the multi-page static marketing build.

## Why

The company, product, privacy, and support pages must build independently into one deployable directory.

## How

It sets the marketing root and public assets, fixed local ports, `dist` output, and four Rollup HTML entry points. The Ousia product entry uses its own stylesheet; company and legal/support pages retain the shared styles.
