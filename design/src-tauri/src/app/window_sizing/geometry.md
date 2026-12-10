# Window Bounds Policy

## What

A pure calculation of fitting inner dimensions, minimum size, and outer position.

## Why

Display geometry must be testable independently of native windows and inference.

## How

All bounds use physical pixels. The policy subtracts measured native decorations
from the work area, shrinks only dimensions that exceed it, and clamps the outer
origin. The preferred 1024-by-600-point minimum is scaled and capped to the
fitted size, so minimums cannot force growth. Invalid transient geometry is
ignored. Tests cover short desktops, scaling, decorations, negative monitor
coordinates, existing smaller sizes, and idempotence.
