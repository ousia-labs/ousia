# Offline Article Processor

## What

Minimal entry point for a hidden trusted processing webview.

## Why

Website JavaScript must not control sanitization or fetch resources during parsing.

## How

`article-process.html` denies network/resources except bundled scripts and IPC.
The processor announces readiness, accepts native-delivered capture tickets, calls
shared extraction, and returns a bounded extracted article or localized error code.
Native completion validates the ticket and publishes directly. The processor has
no editor, user storage, account, or general application-command access.
