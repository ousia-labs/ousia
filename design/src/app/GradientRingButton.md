# Gradient Analysis Control

## What

Provides the branded analysis mark and shared connected, labelled command button.

## Why

Analysis needs a recognizable status and action surface with reduced-motion support.

## How

The button joins the left-hand ring and outlined label with a single midpoint
connector. It accepts progress/cancel content and button semantics but no
tooltip title. A visible label supplies the default
accessible name. Labels fit their content and wrap when constrained rather than
truncating. The mark rotates only when explicitly spinning during analysis;
idle hover does not rotate it. External hover handlers pass through for cancellation.
Motion layout transitions soften size and position changes over 180 ms; child
layout elements keep the ring and label text from stretching with the outline.
Animations respect reduced-motion preferences; cancellation retains its stop cue.
The exported brand gradient also supplies the desktop conversation breathing
ring, so its colours match without duplicating the palette.
Both ring variants use the inherited surface background for their center: white
over the document and light grey in chat, without a hover fill change.
