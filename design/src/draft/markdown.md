# Markdown Conversion

## What

Converts between stored Markdown and TipTap HTML.

## Why

Authored files must remain clean Markdown while the editor uses a structured document model.

## How

It parses supported blocks, delegates inline parsing/escaping to `inlineMarkdown`,
normalizes paragraphs, and serializes editor HTML back to Markdown. Nested bold
and italic round-trip; underline uses `<u>` and subtitles use `##` headings.
Existing exact inline subtitle wrappers normalize one way to whole-paragraph
headings while retaining surrounding text; no inline subtitle is emitted.
No arbitrary HTML/attributes are accepted. Escaped wrappers and code stay literal.
Typed punctuation/tags are escaped, code retains literal content, and emphasis
edge whitespace is kept outside delimiters. Headings preserve block identity,
hard breaks, inline marks, and empty-heading structure. Literal hashes are escaped;
Tiptap navigation IDs never enter Markdown.
Web links and the allowlisted document action links round-trip with their
labels intact. Unknown internal destinations remain plain Markdown text.
Delegates lists to `listMarkdown`: bullet/numbered prefixes, starts, nesting,
continuations, and indented internal blank lines survive as one top-level source
block. Lists are not flattened into paragraphs. Literal list-like paragraph
starts are escaped, so ordinary text does not acquire list formatting on reopen.
