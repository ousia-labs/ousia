use super::{security::*, Imports};
use tauri::{LogicalPosition, LogicalSize, Manager, Rect};

pub const BAR_HEIGHT: f64 = 72.;
pub const ERROR_BAR_HEIGHT: f64 = 120.;

pub fn bounds(window: LogicalSize<f64>, error: bool) -> (Rect, Rect) {
    let bar_height = if error { ERROR_BAR_HEIGHT } else { BAR_HEIGHT }.min(window.height);
    let page = Rect {
        position: LogicalPosition::new(0., 0.).into(),
        size: window.into(),
    };
    let controls = Rect {
        position: LogicalPosition::new(0., (window.height - bar_height).max(0.)).into(),
        size: LogicalSize::new(window.width, bar_height).into(),
    };
    (page, controls)
}

pub fn apply(app: &tauri::AppHandle) -> tauri::Result<()> {
    // Never hold the session mutex while synchronously calling the UI thread.
    let error = {
        let state = app.state::<Imports>();
        let state = state.0.lock().unwrap();
        let Some(s) = state.as_ref() else {
            return Ok(());
        };
        s.toolbar_has_error
    };
    let (Some(window), Some(page), Some(controls)) = (
        app.get_window(WINDOW),
        app.get_webview(PAGE),
        app.get_webview(WINDOW),
    ) else {
        return Ok(());
    };
    let size = window
        .inner_size()?
        .to_logical::<f64>(window.scale_factor()?);
    let (page_bounds, control_bounds) = bounds(size, error);
    page.set_bounds(page_bounds)?;
    controls.set_bounds(control_bounds)?;
    if !cfg!(target_os = "macos") {
        controls.show()?;
    } else {
        controls.hide()?;
    }
    #[cfg(target_os = "macos")]
    super::toolbar::layout(app)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn website_is_full_size_and_controls_cover_only_the_bottom() {
        for width in [640., 1000., 1920.] {
            for scale in [1., 2.] {
                let window =
                    tauri::PhysicalSize::new(width * scale, 760. * scale).to_logical::<f64>(scale);
                let (page, controls) = bounds(window, false);
                let page_size = page.size.to_logical::<f64>(scale);
                let position = controls.position.to_logical::<f64>(scale);
                let size = controls.size.to_logical::<f64>(scale);
                assert_eq!(
                    page.position.to_logical::<f64>(scale),
                    LogicalPosition::new(0., 0.)
                );
                assert_eq!(page_size, window);
                assert_eq!(
                    position,
                    LogicalPosition::new(0., window.height - BAR_HEIGHT)
                );
                assert_eq!(size, LogicalSize::new(window.width, BAR_HEIGHT));
            }
        }
    }

    #[test]
    fn error_bar_grows_upwards_without_resizing_the_website() {
        let (page, controls) = bounds(LogicalSize::new(640., 480.), true);
        assert_eq!(
            page.size.to_logical::<f64>(1.),
            LogicalSize::new(640., 480.)
        );
        assert_eq!(controls.position.to_logical::<f64>(1.).y, 360.);
        assert_eq!(controls.size.to_logical::<f64>(1.).height, ERROR_BAR_HEIGHT);
    }
}
