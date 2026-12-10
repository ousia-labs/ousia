# Export Document Dialog

## What

Selects an export format and reports export failures.

## Why

PDF, DOCX, and Markdown export should be explicit without adding format controls to the editor.

## How

It presents the supported formats in a modal, submits the selected format, and uses a separate localized error dialog.
Format buttons use the shared neutral hover background when enabled.
