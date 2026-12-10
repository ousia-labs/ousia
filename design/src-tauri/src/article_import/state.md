# Import Session State

## What

A bounded desktop capture session with one publication gate.

## Why

Only a valid result of the current user-requested capture may create a document.

## How

Tracks UUID, actual URL, navigation generation, one-use ticket, processor
readiness, locale, and presentation state. No preview or saved-document payload
is returned to the controller. Capture/processing expires after 20 seconds;
slow loads become retryable after 30 seconds; sessions expire after 30 minutes.
Completion checks the ticket/phase/deadline and bounded extracted title, original
title, and Markdown before calling publication under the caller's session lock.
Success consumes the ticket and enters a terminal saved state before close.
Save/extraction failure consumes the ticket and returns to browsing with an
error. Retry needs a fresh capture. Navigation, invalidation, and repeated
callbacks cannot publish. Tests exercise these gates with isolated save closures.
No raw page HTML or credentials are persisted.
