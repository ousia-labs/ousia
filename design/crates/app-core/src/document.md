# Document Contract

## What

Canonical revision-bearing document and paragraph-reference records.

## Why

Use desktop's document identity and validation on every host.

## How

Hashes the JSON title/content tuple with SHA-1 for edit validation. A separate
content_hash helper hashes exact UTF-8 body bytes for analysis identity and
context deduplication; title changes never alter that identity. No whitespace or
Unicode normalization. Trims titles to at most 80 characters and serializes shared
paragraph targets. Hashes are not security credentials.
