# Create Document Dialog

## What

Collects the optional title for a new document.

## Why

Document creation needs a focused entry point without inventing content for the writer.

## How

It manages title input, pending state, validation feedback, and confirmation through
shared dialog controls. An optional desktop import callback exposes an explicit URL
mode with credential-free HTTP(S) validation. The dialog opens in title entry
and lets the user switch to article-link entry and back.
Uses New document, Document title, and Create document, with Write or paste text
and Import an article as the entry choices. Ordinary editor paste is unchanged;
opening the browser does not create a document or overwrite existing writing.
