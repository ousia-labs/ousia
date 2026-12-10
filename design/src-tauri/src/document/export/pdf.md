# PDF Export

## What

Renders an Ousia document into a paginated PDF.

## Why

Fixed-layout export needs deterministic wrapping and page breaks with embedded
fonts.

## How

It measures text with font faces, wraps title and body lines to the page width,
applies explicit line styles, adds pages as needed, and writes the final PDF
bytes.
