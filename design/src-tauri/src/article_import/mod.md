# Desktop Article Import

## What

Coordinates user-requested capture, isolated extraction, and direct draft creation.

## Why

One acceptance should import a document without exposing application writes
to the website or adding a separate review/save path.

## How

Owns one mutex-protected native session. Capture and processor callbacks require
the expected phase, one-use ticket, caller, URL, generation, and deadline.
Validated extraction publishes immediately through normal document persistence
using the extracted title and existing provenance fields. The session lock
serializes publication against cancellation/navigation. After releasing it,
success emits the existing main-window document-open event and closes/focuses
the workspace. A repeated or stale result cannot publish again.
Extraction/save failure invalidates the ticket and returns to retryable browsing.
There is no separate save command or preview state, and no automatic analysis.
The capture callback belongs only to the narrowly permissioned article-capture
plugin. Trusted controls provide bounded labels/errors and request capture or
cancel; layout remains native-owned.
