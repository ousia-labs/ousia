# Settings Service

## What

Typed IPC for language, working mode, account state and model selection.

## Why

Keep configuration and account lifecycle owned by the backend.

## How

Reads the flat shared inference state, initializes or saves language, signs in or out, and loads the catalog separately from status. Selection saves submit the complete model/reasoning pair. There are no local runtime commands.
