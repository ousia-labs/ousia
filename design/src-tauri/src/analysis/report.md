# Analysis Debug Report

## What

Writes the human-readable and structured report for recorded analysis runs.

## Why

Development analysis failures need inspectable model output and coverage data.

## How

It compares provisional and final assessments, attaches Rust-derived paths to
model explanations, ignores paragraph-link markup when identifying semantic
changes, and writes JSON plus a concise Markdown summary into the run recording
directory.
