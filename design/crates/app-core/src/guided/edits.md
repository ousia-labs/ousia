# Guided Edit Validation

## What

Structured reply schema, paragraph references, and revision operations.

## Why

Prevent generated edits from changing unrelated or stale text.

## How

Validates exact source text, Unicode boundaries, titles, paragraph identities, declared references, and move conflicts. Computes the resulting document and paragraph-ID mapping without IO.
One paragraph_blocks serializer supplies both analyzed and current context, using
the same p1/p2 IDs and exact paragraph slices as edit/reference validation.
Replacements permit ordinary paragraphs, whole-block `##` subtitles, and separate
bullet/numbered list blocks. Each list keeps one source identity; continuations,
internal blank lines, and nested items are indented. Mixed root block/list types,
embedded headings/lists in ordinary text, and unsupported block formatting are
rejected so editor round-trips preserve source identities.
