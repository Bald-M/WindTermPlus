// A release build must not open a console window beside the application.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use eframe::egui;
use windterm_plus::TerminalApp;

fn main() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/WindTermPlus.png"))
        .expect("bundled PNG icon");
    let options = eframe::NativeOptions {
        dithering: false,
        viewport: egui::ViewportBuilder::default()
            .with_title("WindTermPlus")
            .with_icon(icon)
            .with_app_id("WindTermPlus")
            .with_inner_size([1160., 740.])
            .with_min_inner_size([650., 440.]),
        ..Default::default()
    };
    eframe::run_native(
        "WindTermPlus",
        options,
        Box::new(|cc| Ok(Box::new(TerminalApp::new(&cc.egui_ctx)))),
    )
}
