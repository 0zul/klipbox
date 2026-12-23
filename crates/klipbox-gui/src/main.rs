#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod crash;
mod os_integration;
mod theme;
mod ui;

pub use klipbox_core::{binaries, disk, engine, logger, model, runtime, updater};

use gpui_kit::component::TitleBar;
use gpui_kit::*;
use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::prelude::*;

fn main() {
    let filter = Targets::new()
        .with_default(LevelFilter::WARN)
        .with_target("klipbox", LevelFilter::INFO)
        .with_target("gpui::text_system", LevelFilter::ERROR);
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer())
        .with(filter)
        .init();
    crash::install();
    logger::info(
        "App",
        format!(
            "Starting Klipbox v{} ({}) (log file: {})",
            env!("CARGO_PKG_VERSION"),
            env!("KLIPBOX_GIT_HASH"),
            logger::log_file_path().display()
        ),
    );

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            let initial_theme = model::AppSettings::load().theme;
            theme::apply_studio_theme(initial_theme, cx);

            cx.on_app_quit(|_| async {
                engine::kill_all_active_processes();
            })
            .detach();

            let bounds = Bounds::centered(None, size(px(1200.), px(800.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(680.), px(520.))),
                ..TitleBar::window_options()
            };

            gpui_kit::open_window(options, cx, |window, cx| {
                window.set_window_title("Klipbox — Media Studio");
                cx.new(|cx| ui::KlipboxApp::new(window, cx))
            })
            .detach_and_log_err(cx);

            cx.activate(true);
        });

    engine::kill_all_active_processes();
}
