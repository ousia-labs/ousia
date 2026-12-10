# Analysis Recording

## What

Records opt-in development traces for analysis runs and provider turns.

## Why

Prompt, response, timing, repair, request-ID, and incomplete-response diagnostics
are needed to investigate analysis failures without changing production output.

## How

It creates private per-run directories, appends crash-tolerant journal events,
updates structured traces atomically, and finalizes readable reports.

Test fixtures supply explicit OpenAI model provenance, with no inferred model default.
