# Source Paragraph Adapter

## What

Re-export of app-core's canonical paragraph implementation.

## Why

Keep analysis and Guided source segmentation identical.

## How

Desktop analysis imports the shared byte-span and indexed-draft helpers through this module; portable tests live with the core.
