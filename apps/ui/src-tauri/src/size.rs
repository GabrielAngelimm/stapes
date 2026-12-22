//! How large a window is: as large as the text of Windows asks for and the screen allows.

use tauri::utils::config::WindowConfig;
use tauri::{LogicalSize, Monitor, PhysicalSize, WebviewWindow};

/// A window's entry in `tauri.conf.json` at the scale its page is drawn, and that scale: the one of
/// the text of Windows or, on a screen without room for that, the largest at which the whole page
/// still fits.
pub(crate) fn sized(
    config: &WindowConfig,
    text: f64,
    room: LogicalSize<f64>,
) -> (WindowConfig, f64) {
    let largest = |room: f64, smallest: Option<f64>| smallest.map_or(text, |size| room / size);
    let scale = text
        .min(largest(room.width, config.min_width))
        .min(largest(room.height, config.min_height));
    let sized = WindowConfig {
        width: (config.width * scale).min(room.width),
        height: (config.height * scale).min(room.height),
        min_width: config.min_width.map(|width| width * scale),
        min_height: config.min_height.map(|height| height * scale),
        ..config.clone()
    };
    (sized, scale)
}

/// The most a window may take of a screen (a small laptop, a remote session), so that its title
/// bar and edges stay within reach.
pub(crate) fn room_on(monitor: &Monitor) -> LogicalSize<f64> {
    const SHARE: f64 = 0.96;
    let area = monitor.work_area().size;
    let LogicalSize { width, height } = area.to_logical::<f64>(monitor.scale_factor());
    LogicalSize::new(width * SHARE, height * SHARE)
}

/// Whether the whole window has room on the screen it is on.
pub(crate) fn fits_the_screen(window: &WebviewWindow) -> bool {
    let (Ok(Some(monitor)), Ok(size)) = (window.current_monitor(), window.outer_size()) else {
        return true;
    };
    let area = monitor.work_area().size;
    size.width <= area.width && size.height <= area.height
}

/// Shrinks a window that does not fit the screen it opened on: the player left it on a larger one.
pub(crate) fn fit_to_screen(window: &WebviewWindow, config: &WindowConfig) {
    let (Ok(Some(monitor)), Ok(size)) = (window.current_monitor(), window.outer_size()) else {
        return;
    };
    let room = room_on(&monitor).to_physical::<u32>(monitor.scale_factor());
    let fitted = |size: PhysicalSize<u32>| {
        PhysicalSize::new(size.width.min(room.width), size.height.min(room.height))
    };
    if fitted(size) == size {
        return;
    }
    let smallest = LogicalSize::new(
        config.min_width.unwrap_or_default(),
        config.min_height.unwrap_or_default(),
    );
    let _ = window.set_min_size(Some(fitted(smallest.to_physical(monitor.scale_factor()))));
    let _ = window.set_size(fitted(size));
    let _ = window.center();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_grows_with_the_text_of_windows_while_its_page_fits_the_screen() {
        let config = WindowConfig {
            width: 1000.0,
            height: 700.0,
            min_width: Some(800.0),
            min_height: Some(600.0),
            ..WindowConfig::default()
        };
        let size = |text, room: (f64, f64)| {
            let (sized, scale) = sized(&config, text, LogicalSize::from(room));
            let smallest = (sized.min_width, sized.min_height);
            (scale, (sized.width, sized.height), smallest)
        };
        let desktop = (1800.0, 975.0);
        assert_eq!(
            size(1.0, desktop),
            (1.0, (1000.0, 700.0), (Some(800.0), Some(600.0)))
        );
        assert_eq!(
            size(1.5, desktop),
            (1.5, (1500.0, 975.0), (Some(1200.0), Some(900.0)))
        );
        assert_eq!(
            size(2.0, desktop),
            (1.625, (1625.0, 975.0), (Some(1300.0), Some(975.0)))
        );
        assert_eq!(
            size(1.0, (600.0, 500.0)),
            (0.75, (600.0, 500.0), (Some(600.0), Some(450.0)))
        );
    }
}
