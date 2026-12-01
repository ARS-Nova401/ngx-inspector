#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod drs;
mod gpu;
mod inspect;
mod layout;
mod nip;
mod online;
mod platform;
mod scan;
mod stage;
mod state;
mod theme;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let viewport = egui::ViewportBuilder::default()
        .with_title("ngx-inspector")
        .with_inner_size([1440.0, 900.0])
        .with_min_inner_size([760.0, 550.0])
        .with_transparent(true);
    eframe::run_native(
        "ngx-inspector",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(state::App::new(&cc.egui_ctx)))),
    )
}
