# Argument Requests

## What

Builds integrated-analysis and repair requests.

## Why

Prompt assembly and output token budgeting are request concerns, not graph
construction concerns.

## How

It combines the indexed draft, provisional assessment, instructions, schema,
language, reasoning effort, and a source-scaled output budget of 12,288–49,152
tokens. The request constructor takes the selected language directly; initial
and repair requests receive identical shared document-opening instructions.
The requested output budget is recorded but not forwarded to Codex; the provider
controls the actual limit. There is no local context estimate or local-model branch.
Paragraph labelling comes from the shared source-paragraph formatter.
