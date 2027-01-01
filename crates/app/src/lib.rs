//! The desktop app. `shell` is the window around the tools; each tool is a module in `tools`.

pub mod clock;
pub mod config;
pub mod demo;
pub mod icon;
pub mod load;
pub mod report;
pub mod shell;
pub mod state;
pub mod store;
pub mod theme;
pub mod tools;
pub mod ui;
pub mod updates;

use cloud_gcp::Cloud;
use gpui_kit::component::TitleBar;
use gpui_kit::{AnyWindowHandle, App, Bounds, Entity, Task, WindowBounds, WindowOptions, point, px, size};
use shell::Shell;
use state::AppState;
use std::path::PathBuf;

pub const MIN_SIZE: (f32, f32) = (900.0, 600.0);

/// Prepares everything a window needs. Call once.
pub fn init(cloud: Cloud, data_dir: PathBuf, cx: &mut App) {
    gpui_kit::init(cx);
    theme::init(cx);
    AppState::install(cloud, data_dir, cx);
    updates::install(None, cx);
    shell::actions::bind_keys(cx);
    ui::actions::bind_keys(cx);
    ui::notice::bind_keys(cx);
    for tool in tools::TOOLS {
        (tool.bind_keys)(cx);
    }
}

pub fn open_main_window(cx: &mut App) -> Task<Result<(AnyWindowHandle, Entity<Shell>), anyhow::Error>> {
    use cloud_core::settings::{WindowPlace, fit_window};
    let displays: Vec<WindowPlace> = cx
        .displays()
        .iter()
        .map(|d| {
            let b = d.bounds();
            WindowPlace {
                x: b.origin.x.into(),
                y: b.origin.y.into(),
                width: b.size.width.into(),
                height: b.size.height.into(),
            }
        })
        .collect();
    let bounds = match AppState::settings(cx).window {
        Some(place) => {
            let p = fit_window(place, &displays, MIN_SIZE);
            Bounds::new(point(px(p.x), px(p.y)), size(px(p.width), px(p.height)))
        }
        None => Bounds::centered(None, size(px(1440.), px(900.)), cx),
    };
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(MIN_SIZE.0), px(MIN_SIZE.1))),
        titlebar: Some(gpui_kit::TitlebarOptions {
            // In the middle of the bar, which is higher than the toolkit's, and above the rail.
            traffic_light_position: Some(point(px(17.), px(17.))),
            ..TitleBar::title_bar_options()
        }),
        ..TitleBar::window_options()
    };
    gpui_kit::open_window(options, cx, |window, cx| {
        use gpui_kit::AppContext as _;
        cx.new(|cx| Shell::new(window, cx))
    })
}
