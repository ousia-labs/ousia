# Article Extraction

## What

Shared deterministic article extraction and conversion to Ousia Markdown.

## Why

Imported prose must remain editable and safe without a hosted scraper or model rewrite.

## How

Readability processes a detached, bounded DOM in the network-disabled processor.
Native-captured URL metadata resolves links without an HTML base element. Section
headings become subtitles; media is omitted, captions retained, and tables/math
simplified to text. Returns only the extracted title (at most 80 characters),
bounded original title, and Markdown for direct native publication.
DOMPurify allowlists supported HTML before the existing
Markdown boundary. Website scripts, styles, executable/internal links, and form
data cannot survive. Ordinary HTML indentation collapses; explicit breaks/code
whitespace remain. Capture, depth, element count, and output limits fail explicitly.
