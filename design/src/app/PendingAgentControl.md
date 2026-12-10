# Pending Agent Control

## What

Shows a breathing gradient ring and “Thinking…” during desktop conversation
requests, with cancellation after deliberate hover.

## Why

The branded waiting state leaves conversation direction open. Deliberate cancel
intent avoids making a newly started request look immediately cancelled.

## How

The ring reuses the exported brand gradient in a fixed 20 px box. CSS varies its
scale and opacity over 4.8 seconds, keeping the colours stationary and the label
still. Reduced-motion preferences keep the ring static. Both conversation modes
use the same localized Thinking status; Cancelling disables the button. A
separate status announcement is unaffected by decorative animation or hover.

Hover intent initially waits 450 ms. Once the pointer leaves an enabled cancel
control, later hovers reveal cancel immediately. Leaving hides cancel; disabling
cancellation resets the history and clears pending timers. Keyboard focus is
immediate. Cancel presentation pauses and hides the ring and displays a stop
square. Analysis commands share the unchanged hover-intent hook.
