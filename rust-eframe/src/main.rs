#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod drs;
mod gpu;
mod inspect;
mod layout;
mod nip;
mod online;
mod payload;
mod platform;
mod scan;
mod stage;
mod state;
mod theme;
mod update;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let icon = image::load_from_memory(include_bytes!("../assets/mark.png"))
        .expect("Embedded app icon is valid")
        .into_rgba8();
    let (width, height) = icon.dimensions();
    let viewport = egui::ViewportBuilder::default()
        .with_title("ngx-inspector")
        .with_icon(egui::IconData {
            rgba: icon.into_raw(),
            width,
            height,
        })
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
