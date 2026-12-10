# Welcome Installation

## What

Installs the compiled introduction and saved analysis once per application database.

## Why

New and existing testers can explore working feedback without running inference.
Their documents, later intro edits, and deletions must remain untouched.

## How

An immediate SQLite transaction checks the stable installation key, creates a
fresh editable draft and branch, persists its analysis, and records installation.
Only the new UUID directory is written; failed transactions remove that directory.
The installation marker survives deletion and is independent of bundle updates.
App Store startup invokes installation; no model, network, or provider session is
needed. A process crash before commit can leave an unreferenced draft directory.

The generated `welcome_bundle.json` contains the linked draft, assessment, graph,
six feedback perspectives, overview, and Guided opening for “Ousia - Get to the
Substance”, using its completed Astra analysis. Section headings, the six labels,
and the closing invitation link to existing app views and dialogs. The introductory
sentence about overview, feedback, and guided revision remains plain text.
The export script `scripts/export-welcome-document.mjs` verifies the selected
snapshot's source hash, assessment source, title, and prepared openings.
`scripts/welcome-navigation.mjs` adds links and accepts only the introduction's
known six-item list formatting change; wording changes fail. It rebases UTF-8
graph spans and paragraph destinations while retaining analysis judgments.
Its allowlist excludes raw responses, personal
conversations, provider bindings, credentials, and original document identities.
`include_str!` embeds the resource in both architectures; it changes only through
an explicit export, never by copying the developer's database into the release.
