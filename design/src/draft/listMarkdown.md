# List Markdown

## What

Shared safe parsing and serialization of bullet and numbered list blocks.

## Why

List structure must survive editor saves without splitting source identities.

## How

Uses the installed Marked lexer and an explicit safe token renderer, sharing
inline escaping/allowlisted links with the normal Markdown boundary. Supports
numbering starts, nested lists, hard breaks, and multiple item paragraphs.
Checkbox-looking text stays literal; no task-list syntax is enabled.
Actual empty lines separate top-level lists from other source blocks. Canonical
serialization indents continuation lines, including internal blank lines, so
one top-level list remains one blank-line-delimited source paragraph.

HTML attributes/events are never rendered from list text. Numbering is emitted
from validated DOM starts; item structure comes from editor nodes, not raw HTML.
