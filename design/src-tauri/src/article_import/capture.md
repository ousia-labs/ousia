# Rendered DOM Capture

## What

Small native-injected script returning the website's rendered HTML.

## Why

JavaScript-generated prose must be captured without trusting the site to sanitize it.

## How

On explicit import, native code substitutes a one-use capture ticket. The script
bounds element count and HTML length, then calls the sole `article-capture` plugin
return command allowed by the remote-view capability.
Native code independently checks UTF-8 size, caller identity, navigation, and time.
Captured HTML is untrusted temporary data and is never directly displayed or saved.
