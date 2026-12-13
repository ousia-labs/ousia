# Welcome Installation

## What

Installs each edition of the compiled introduction and its analysis once per database.

## Why

New and existing testers can explore working feedback without running inference.
Their documents, later intro edits, and deletions must remain untouched.

## How

The installation key changes only for a new edition. For records without an
edition, compare the snapshot saved at installation with the bundled text.
An existing match keeps its document ID, edits and title. A deleted copy stays
deleted. An earlier text gets a separate new draft at the top of the sidebar.

An immediate SQLite transaction records the edition, root branch and analysis.
Only the new UUID directory is written. Failed transactions remove it.
App Store startup runs the installer offline before inference starts.
A process crash before commit can leave an unreferenced draft directory.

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
