# Inline Markdown

## What

Safe parsing and canonical text/emphasis helpers for stored inline formatting.

## Why

Combined bold/italic and underline must survive saves without
turning literal syntax or arbitrary HTML into executable content.

## How

Uses Marked's inline lexer, then renders only supported emphasis, code, breaks,
web links, and the exact app-action allowlist. HTML is restricted to exact `<u>`
wrappers; attributes and other HTML are escaped. For paragraph conversion only,
exact old subtitle wrappers are removed and flagged for a one-way block migration;
escaped wrappers and code remain literal. Unknown
destinations remain literal text. Escaped Markdown preserves typed punctuation
and literal tags. Emphasis wrapping moves edge whitespace outside delimiters so
stored formatting is valid Markdown. Block conversion remains in `markdown.ts`.
Escapes literal bullet/numbered starts at text-line boundaries so saving a plain
paragraph cannot turn it into a list. Actual list prefixes belong to the block serializer.
