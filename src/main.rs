#![cfg_attr(not(any(debug_assertions, test)), windows_subsystem = "windows")]

#[macro_use]
mod i18n;
mod activity;
mod app;
mod config;
mod hints;
mod input;
mod keys;
mod palette;
mod paths;
mod project;
mod search;
mod session;
mod ui;
mod updates;
mod view;
mod window;

use eframe::egui;

fn main() -> eframe::Result {
    i18n::init();
    let mut args = std::env::args_os().skip(1);
    let folder_launch = args.next().as_deref() == Some(std::ffi::OsStr::new("--directory"));
    if folder_launch {
        let Some(dir) = args.next() else {
            return Ok(());
        };
        if std::env::set_current_dir(dir).is_err() {
            return Err(eframe::Error::AppCreation(
                i18n::tr("Invalid startup directory").into(),
            ));
        }
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Velox Terminal")
            .with_drag_and_drop(true)
            .with_decorations(false)
            .with_inner_size([1120.0, 680.0])
            .with_min_inner_size([540.0, 320.0])
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
                    .expect("invalid app icon"),
            ),
        ..Default::default()
    };
    eframe::run_native(
        "Velox Terminal",
        options,
        Box::new(move |cc| Ok(Box::new(app::Velox::new(cc, folder_launch)))),
    )
}
