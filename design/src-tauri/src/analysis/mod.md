# Analysis Workflow

## What

Defines the shared analysis snapshot state and exposes the analysis API.

## Why

All analysis stages must publish one revision-consistent result while their
implementation remains separated by responsibility.

## How

It owns shared snapshot types and delegates conversation grounding,
orchestration, paragraph-link parsing, reporting, projection, and persistence
to child modules.
The public refresh entry point reports progress and supports cancellation;
conversation checkpoints are the shared projection of stored analysis.
The bundled-analysis module imports the release introduction through the same
snapshot types and persistence path.
It exports the persistence operation for marking an overview revealed.
Pure assessment parsing and normalization live in `assessment_contract`,
independent of the database.

Exports the common checkpoint projection for desktop Guided and feedback. Conversation-cycle storage and context orchestration are separate from analysis generation; no copied cross-discussion context module remains.
