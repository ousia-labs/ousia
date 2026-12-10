# Shared OpenAI Picker

## What

The desktop model and reasoning-depth settings form.

## Why

Display backend choices with the same controls as other Settings fields.

## How

Loads the explicit catalog when Settings opens, separately from account polling.
Renders all backend options; model changes use the backend's retained-depth
proposal. Saves only complete pairs and displays unavailable values/errors.
Busy and generation guards prevent overlapping UI writes and stale publication.
No Automatic option, local effort list, or reload action.

Model and Reasoning depth use the same Select primitives, separate medium-weight
labels and row spacing as the other desktop Settings
controls.
Unset values stay blank without an empty menu item or automatic selection.
Descriptions are not rendered; backend metadata and validation remain unchanged.
