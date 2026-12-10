# Settings Dialog

## What

Desktop language, model, reasoning depth and account controls.

## Why

Provide one focused configuration surface using the existing Settings design.

## How

Loads language and polls flat account state every 750 ms while open. Signed-in accounts show the shared OpenAiSelectionFields with boxed selectors; catalog discovery is separate from polling. Sign-in guidance focuses the account section, actions expose busy and error states, and diagnostics mount only in development. No provider selection, local installation controls or empty local sections remain.
