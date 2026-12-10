use std::sync::{Arc, Mutex};

use tauri::{Manager, PhysicalPosition, PhysicalSize, WebviewWindow, WindowEvent};
use tauri_plugin_window_state::{StateFlags, WindowExt};

mod geometry;

use geometry::{fit, Bounds};

pub(super) fn state_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_window_state::Builder::default()
        .with_filename("window-state.json")
        .with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED)
        .with_filter(|label| label == "main")
        .skip_initial_state("main")
        .build()
}

#[derive(Default)]
struct SizingState {
    display: Option<(Bounds, f64)>,
    minimum: Option<(u32, u32)>,
    applying: bool,
}

pub(super) fn install(app: &tauri::AppHandle) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window("main") else {
        return Ok(());
    };
    if let Err(error) = window.restore_state(StateFlags::SIZE | StateFlags::POSITION) {
        eprintln!("[ousia] Could not restore window bounds: {error}");
    }
    let state = Arc::new(Mutex::new(SizingState::default()));
    adapt(&window, &state, true)?;
    if let Err(error) = window.restore_state(StateFlags::MAXIMIZED) {
        eprintln!("[ousia] Could not restore maximized window state: {error}");
    }
    let tracked = window.clone();
    window.on_window_event(move |event| {
        let ensure_visible = match event {
            WindowEvent::Focused(true) => true,
            WindowEvent::Moved(_)
            | WindowEvent::Resized(_)
            | WindowEvent::ScaleFactorChanged { .. } => false,
            _ => return,
        };
        if let Err(error) = adapt(&tracked, &state, ensure_visible) {
            eprintln!("[ousia] Could not fit window to desktop: {error}");
        }
    });
    window.show()?;
    window.set_focus()?;
    Ok(())
}

fn adapt(
    window: &WebviewWindow,
    state: &Mutex<SizingState>,
    ensure_visible: bool,
) -> tauri::Result<()> {
    {
        let mut state = state.lock().expect("window sizing state poisoned");
        if state.applying {
            return Ok(());
        }
        state.applying = true;
    }
    let result = fit_window(window, state, ensure_visible);
    state.lock().expect("window sizing state poisoned").applying = false;
    result
}

fn fit_window(
    window: &WebviewWindow,
    state: &Mutex<SizingState>,
    ensure_visible: bool,
) -> tauri::Result<()> {
    if window.is_fullscreen()? || window.is_maximized()? || window.is_minimized()? {
        return Ok(());
    }
    let monitor = match window.current_monitor()? {
        Some(monitor) => monitor,
        None => match window.primary_monitor()? {
            Some(monitor) => monitor,
            None => return Ok(()),
        },
    };
    let area = monitor.work_area();
    let work = Bounds {
        x: area.position.x,
        y: area.position.y,
        width: area.size.width,
        height: area.size.height,
    };
    let position = window.outer_position()?;
    let outer = window.outer_size()?;
    let inner = window.inner_size()?;
    let scale = window.scale_factor()?;
    let Some(fitted) = fit(
        work,
        Bounds {
            x: position.x,
            y: position.y,
            width: outer.width,
            height: outer.height,
        },
        (inner.width, inner.height),
        scale,
    ) else {
        return Ok(());
    };
    let (display_changed, minimum_changed) = {
        let state = state.lock().expect("window sizing state poisoned");
        (
            state.display != Some((work, scale)),
            state.minimum != Some(fitted.minimum),
        )
    };
    if minimum_changed {
        window.set_min_size(Some(PhysicalSize::new(fitted.minimum.0, fitted.minimum.1)))?;
    }
    let resized = fitted.inner != (inner.width, inner.height);
    if resized {
        window.set_size(PhysicalSize::new(fitted.inner.0, fitted.inner.1))?;
    }
    // Do not snap back ordinary same-display dragging. Reposition only to recover
    // visibility or to accompany a size/display change.
    if (ensure_visible || display_changed || resized) && fitted.position != (position.x, position.y)
    {
        window.set_position(PhysicalPosition::new(fitted.position.0, fitted.position.1))?;
    }
    let mut state = state.lock().expect("window sizing state poisoned");
    state.display = Some((work, scale));
    state.minimum = Some(fitted.minimum);
    Ok(())
}
