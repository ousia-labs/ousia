# Import UI Entry Point

## What

Bootstraps the separate trusted desktop import surface.

## Why

An import window must not initialize the main workspace or its account services.

## How

`article-import.html` loads React, shared styles/localization, and ImportWindow.
Vite builds this and the processor as separate entries alongside the main app.
The native command boundary gives each view only its dedicated operations.
