# Inference Settings Tests

## What

Persistence and concurrent-write checks using temporary settings files.

## Why

Language updates must not lose model/reasoning choices, and the pair must remain atomic.

## How

Verifies first-language initialization, independent language and selection writes, the complete saved pair, the fresh two-field contract, and rejection of invalid language values. Shared inference tests cover account state, catalog selection and transport lifecycle.
