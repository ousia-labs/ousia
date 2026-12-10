# Document Import

Parked, 2026-10-07. PDF, Word, and Apple Pages import is not scheduled for
implementation. This note records the discussion, not a design commitment.

## Purpose

Import could let writers bring existing text into Ousia for thinking, feedback,
and revision. The unresolved question is whether that means extracting content
or faithfully opening an external document. Those are different product promises.

## Why It Is Parked

Ousia uses a continuous writing surface, not a paginated document model.
Faithful document editing would require broader formatting, layout, and storage
support and could pull the product toward being a word processor.

Page breaks, margins, and running headers are different from meaningful content
such as tables, footnotes, images, and captions. Flattening the latter can lose
meaning, even when the resulting text looks readable. Conversion to Markdown
alone does not solve this.

## Possible Limited Scope

A future import could create an Ousia working copy without reproducing the
original document. This was suggested, but has not been adopted:

- Leave the original file unchanged.
- Preserve only structures the editor and stored Markdown can round-trip.
- Preview the extracted content and clearly flag unsupported or omitted content.
- Do not promise pagination, layout fidelity, or export back into the source
  format with its original formatting intact.

Page numbers could remain source-reference metadata without introducing pages
into the editor. Additional editing features should serve writing itself, not
just increase the number of external formats Ousia can claim to open.

## Technical Options To Revisit

AnyDoc by Firecrawl was raised as a Rust-based conversion candidate. Before
choosing it, verify its current format coverage, license, platform compatibility,
conversion quality, and OCR requirements. Evaluate text-based and scanned PDFs
separately. No converter has been selected or added.

Pages to DOCX to Markdown was discussed as an alternative route. Investigate
whether installed Pages automation can provide the macOS export step, including
installation and permission requirements. Do not assume that route works on
Windows or Linux, or provides an embedded cross-platform Pages converter.

If resumed, prefer shared conversion and validation in the Rust backend, with
thin platform adapters for file access and any native export step. Avoid separate
per-platform import policies; identify platform limitations explicitly.

## Gate Before Implementation

Decide the content-versus-fidelity promise before writing a delivery slice.
Use representative files to test conversion, preview, editing, saving, and
reopening through the actual [Markdown boundary](../src/draft/markdown.md).
Headings and lists must not be assumed to survive just because a converter emits
Markdown. Check reading order, tables, notes, images, Unicode, and malformed files;
define warnings or rejection where meaningful content cannot be preserved.

Also resolve file-size limits, cancellation, temporary-file cleanup, and whether
OCR or conversion sends document content to an external service. Success on macOS
is not evidence that the same path works on Windows or Linux.
