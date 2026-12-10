#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, PartialEq)]
pub(super) struct WindowFit {
    pub inner: (u32, u32),
    pub minimum: (u32, u32),
    pub position: (i32, i32),
}

pub(super) fn fit(work: Bounds, outer: Bounds, inner: (u32, u32), scale: f64) -> Option<WindowFit> {
    if work.width == 0
        || work.height == 0
        || inner.0 == 0
        || inner.1 == 0
        || !scale.is_finite()
        || scale <= 0.0
    {
        return None;
    }
    let frame = (
        outer.width.saturating_sub(inner.0),
        outer.height.saturating_sub(inner.1),
    );
    let available = (
        work.width.checked_sub(frame.0)?,
        work.height.checked_sub(frame.1)?,
    );
    if available.0 == 0 || available.1 == 0 {
        return None;
    }
    let size = (inner.0.min(available.0), inner.1.min(available.1));
    // Minimums cannot force a fitted or user-sized window to grow again.
    let minimum = (
        ((1024.0 * scale).round() as u32).max(1).min(size.0),
        ((600.0 * scale).round() as u32).max(1).min(size.1),
    );
    Some(WindowFit {
        inner: size,
        minimum,
        position: (
            clamp_origin(outer.x, work.x, work.width, size.0 + frame.0),
            clamp_origin(outer.y, work.y, work.height, size.1 + frame.1),
        ),
    })
}

fn clamp_origin(current: i32, start: i32, available: u32, size: u32) -> i32 {
    let start = i64::from(start);
    i64::from(current)
        .clamp(start, start + i64::from(available - size))
        .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(x: i32, y: i32, width: u32, height: u32) -> Bounds {
        Bounds {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn fits_short_work_area_instead_of_requiring_800_points() {
        let result = fit(
            bounds(0, 25, 1440, 690),
            bounds(0, 25, 1440, 800),
            (1440, 800),
            1.0,
        )
        .unwrap();
        assert_eq!(result.inner, (1440, 690));
        assert_eq!(result.position, (0, 25));
        assert_eq!(result.minimum, (1024, 600));
    }

    #[test]
    fn minimum_also_adapts_below_600_points() {
        let result = fit(
            bounds(0, 25, 1000, 540),
            bounds(0, 25, 1440, 800),
            (1440, 800),
            1.0,
        )
        .unwrap();
        assert_eq!(result.inner, (1000, 540));
        assert_eq!(result.minimum, (1000, 540));
    }

    #[test]
    fn accounts_for_retina_pixels_and_native_frame() {
        let result = fit(
            bounds(0, 50, 2560, 1430),
            bounds(0, 50, 2880, 1640),
            (2880, 1600),
            2.0,
        )
        .unwrap();
        assert_eq!(result.inner, (2560, 1390));
        assert_eq!(result.minimum, (2048, 1200));
        assert_eq!(result.position, (0, 50));
    }

    #[test]
    fn accounts_for_side_dock_and_secondary_display_origin() {
        let result = fit(
            bounds(-1850, -100, 1850, 1020),
            bounds(-1920, -140, 1440, 800),
            (1440, 800),
            1.0,
        )
        .unwrap();
        assert_eq!(result.inner, (1440, 800));
        assert_eq!(result.position, (-1850, -100));
    }

    #[test]
    fn preserves_smaller_user_size_and_position() {
        let result = fit(
            bounds(0, 25, 1920, 990),
            bounds(100, 100, 1100, 620),
            (1100, 620),
            1.0,
        )
        .unwrap();
        assert_eq!(result.inner, (1100, 620));
        assert_eq!(result.position, (100, 100));
    }

    #[test]
    fn does_not_enlarge_when_returning_to_a_larger_display() {
        let result = fit(
            bounds(0, 25, 1920, 990),
            bounds(100, 100, 1000, 540),
            (1000, 540),
            1.0,
        )
        .unwrap();
        assert_eq!(result.inner, (1000, 540));
        assert_eq!(result.minimum, (1000, 540));
    }

    #[test]
    fn recovers_bottom_overflow_without_resizing() {
        let result = fit(
            bounds(0, 25, 1440, 690),
            bounds(0, 200, 1200, 600),
            (1200, 600),
            1.0,
        )
        .unwrap();
        assert_eq!(result.inner, (1200, 600));
        assert_eq!(result.position, (0, 115));
    }

    #[test]
    fn fitting_is_idempotent() {
        let work = bounds(0, 25, 1280, 650);
        let first = fit(work, bounds(0, 100, 1440, 822), (1440, 800), 1.0).unwrap();
        let second = fit(
            work,
            bounds(
                first.position.0,
                first.position.1,
                first.inner.0,
                first.inner.1 + 22,
            ),
            first.inner,
            1.0,
        )
        .unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn ignores_temporarily_unavailable_geometry() {
        let outer = bounds(0, 0, 1440, 800);
        assert!(fit(bounds(0, 0, 1440, 0), outer, (1440, 800), 1.0).is_none());
        assert!(fit(bounds(0, 0, 1440, 700), outer, (0, 0), 1.0).is_none());
        assert!(fit(bounds(0, 0, 1440, 700), outer, (1440, 800), f64::NAN).is_none());
        assert!(fit(bounds(0, 0, 1440, 10), outer, (1440, 780), 1.0).is_none());
    }
}
