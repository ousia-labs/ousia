# Analysis Paragraph Links

## What

Parses and resolves private paragraph targets in assessment openings and overviews.

## Why

The analysis can make descriptive phrases clickable without exposing
paragraph IDs or treating citation markup as a change in meaning.

## How

It accepts descriptive Markdown links using `ousia-paragraph:paragraph-N`,
records their text and destination ranges, strips the markup for semantic
assessment comparison, and rejects malformed labels or targets. Integrated
validation separately checks that each target exists in the captured revision.
The shared resolver converts valid targets into message reference IDs with the
captured draft hash, exact paragraph text, and index, preserving visible prose.
Plain text is unchanged; unknown source targets are rejected.
