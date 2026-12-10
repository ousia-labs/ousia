# Analysis Contracts

## What

Defines serializable feedback, analysis, assessment, and analysis-conversation
types shared across backend modules and Tauri commands.

## Why

Persistence, inference, and frontend boundaries need stable identifiers and
validated enum representations.

## How

It centralizes wire shapes, parsing and display rules, perspective ordering,
text-feedback anchors, conversation paragraph references, dependencies, and
assessment state.
Argument verification modes use the shared argument-graph enum directly.
Snapshots expose resolved overview prose and optional revision-bound overview
references; omitted references deserialize as an empty list for older snapshots.
`source_title` and `source_text` identify the immutable analyzed document, while
`is_current` compares it against the current saved document.
`overview_revealed` records first opening and defaults to false when omitted.

Snapshot provenance is required on deserialization and records the actual model;
missing provenance is not replaced with a default.
