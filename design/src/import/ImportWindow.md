# Article Import Controls

## What

Trusted bottom cancel/accept icons for single-action website import.

## Why

The author chooses when the rendered website is ready. The ordinary document
editor handles reading, renaming, and editing after import.

## How

Accept starts native capture; the backend extracts, publishes, opens the new
document, and closes the importer without another UI step. This controller has
no article body, title input, preview, or separate save command.
One locked action path serves native Accept/Cancel intents and web buttons.
Acceptance stays disabled during loading, capture/processing, and stale phase
state. Polling ignores older in-flight results and stops when the session closes.
Failures stay localized and retryable in the bottom bar; cancel invalidates work.
macOS renders the icon bar natively while this view stays hidden and live.
Other desktops use shared icon buttons and tooltips on an opaque backdrop.
The bounded presentation command supplies accessible labels, enabled states,
and errors, never arbitrary layout. No automatic analysis.
