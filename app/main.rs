// A release build must not open a console window beside the application.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use eframe::egui;
use windterm_plus::TerminalApp;

fn main() -> eframe::Result {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() == Some(std::ffi::OsStr::new("--mcp-stdio")) {
        if windterm_plus::mcp_stdio(args.next().as_deref()).is_err() {
            eprintln!("WindTermPlus MCP unavailable. Enable MCP in Preferences → MCP Connectors.");
            std::process::exit(1);
        }
        return Ok(());
    }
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
