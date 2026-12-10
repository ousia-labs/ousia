# Argument Analysis

## What

Provides the argument-analysis facade and integrated analysis orchestration.

## Why

Callers need one stable operation while response parsing and validation remain
separated by responsibility.

## How

It issues one integrated request, permits one repair, records diagnostics, and
returns the graph, findings, graph-grounded cause views, scoped cause revisions,
and paragraph coverage together. Initial and repair requests use the shared
document-opening guidance from `feedback_style`; paragraph-level findings keep
their focused issue contract. Perspective openings explain concrete relationships
and worthwhile improvements without analytical preambles or invented criticism.
Link labels prefer short descriptive phrases, leaving surrounding explanation
unlinked. Rust derives exact revision paths from semantic assessment differences.
Initial and repair instructions share the unsupported-claim eligibility rule:
no incoming support move and no incoming inference with missing premises. Repairs
preserve offered reasoning and select only justified findings instead of deleting
support or inventing a gap to fit a category.
Both initial and repair instructions require empty coverage for absent causes.
Successful parsing normalizes redundant absent-cause coverage without another
turn. When recording is enabled, `absent_cause_views_normalized` records the
cleared canonical links and whether the response came from a repair, alongside
the existing raw response recording.
