# Ordering Initialization

## What

Initializes explicit sidebar positions for ideas and branches.

## Why

Installing saved ordering should preserve the current visible arrangement.

## How

Schema initialization runs this once before version 29: ideas follow descending
creation timestamp/row identity; branches follow creation number within each
parent. Subsequent reads use persisted positions without a creation-order fallback.
