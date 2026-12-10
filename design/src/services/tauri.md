# Tauri Invocation

## What

Provides the normalized low-level Tauri command wrapper.

## Why

Every service should receive consistent runtime detection and JavaScript error objects.

## How

It rejects calls outside Tauri, wraps payloads under the backend command contract, and normalizes thrown values.
