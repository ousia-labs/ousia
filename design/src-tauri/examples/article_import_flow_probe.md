# Native Article Flow Probe

## What

Hidden end-to-end native single-action import and retry check.

## Why

The real desktop engine must capture, extract, publish, and close after one accept.

## How

After a frontend build, serves bundled assets and a synthetic redirected article
over loopback. Uses production import commands and caller guards; only persistence
is replaced by an assertion stub. Checks rendered text, subtitles, absolute links,
captions/media removal, final URL/title, absent processor resource requests, and
forged/late callback rejection. No user data, inference, or screenshots.
The real native checkmark must publish once and close without review. Also checks
empty window title, resize, full website width, bottom bar, native blur, icons,
and accessible labels. The --retry variant fails the first save and verifies a
fresh acceptance recovers without duplicate publication.
A watchdog bounds failures; automatic last-window exit is held until cleanup is
verified. Run the article_import_flow_probe Cargo example in debug mode.
