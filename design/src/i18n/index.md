# Localization Runtime

## What

Initializes i18next and exposes the current interface locale.

## Why

The frontend needs one runtime language source synchronized with backend-owned settings.

## How

It registers the four catalogs, resolves the initial locale, configures React integration, and returns a normalized active locale.
