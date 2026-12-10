# App-server Cycle Fixture

## What

Opt-in embedded app-server test capturing actual outgoing model requests.

## Why

Verify that dynamic context reaches a loaded or compacted thread and new analyses cannot inherit old grounding.

## How

An isolated temporary Codex home and loopback Responses server capture warm
resume, restart, forced local and built-in OpenAI remote compaction, restart after compaction, and
missing/divergent recovery. Actual continuing model inputs must contain exactly
one checkpoint with exact Unicode subtitle/list text and paragraph IDs. Matching
and reverted current text reference its version; edits carry their own text.
Checks focus/outcomes, stable cycle IDs, no old-cycle leakage, retained external-access exclusions, and
provider context-window errors. The built-in provider retains its compressed
Responses Lite transport with synthetic authentication against loopback only.
Uses synthetic replies with no live account; does not evaluate model recall or
live service availability.

The fixture executor holds an explicit model/xhigh pair through the complete cycle rather than an optional reasoning override.
