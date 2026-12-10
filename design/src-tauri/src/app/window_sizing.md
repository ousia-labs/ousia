# Adaptive Window Sizing

## What

Restores the main window's saved bounds and fits it to the current monitor's
usable desktop area.

## Why

Window placement should survive restarts. The Dock, menu bar, display scaling,
and smaller screens must not hide sidebar controls below the visible area.

## How

The Tauri configuration prefers 1440 by 800, centers the initial window, and
enables work-area overflow prevention without fixed minimum dimensions. The
window starts hidden. Setup restores normal bounds, fits them, restores
maximization, and shows the window before initializing inference.

Tauri's pinned window-state plugin tracks only the main window and saves size,
position, and maximization to `window-state.json` in the app configuration
directory on normal exit. Its automatic restoration is disabled so fitting
happens before the window is shown. Visibility, decorations, and fullscreen
are not restored. Missing or unreadable state uses the configured default.
Force termination may lose the latest geometry. No frontend persistence or
permissions are involved; inference settings remain in `settings.json`.

On startup, movement, resizing, scaling, and regained focus, the controller
reads the current monitor's work area and the window's inner and outer bounds.
It applies the geometry policy's size and adaptive minimum. It recovers position
on focus, display changes, or shrinking, without constraining ordinary dragging.
It does not enlarge a smaller window. Fullscreen, maximized, and minimized
windows remain system-controlled. A guard prevents recursive resize handling.
Runtime failures are logged without closing the application.
