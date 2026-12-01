use crate::state::ThemeMode;
use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};

/// Applies calibrated Light or Dark visuals with proportional spacing and single-elevation borders.
pub fn apply_visuals(ctx: &egui::Context, mode: ThemeMode) {
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.window_margin = egui::Margin::same(16);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);

    let accent = Color32::from_rgb(94, 154, 0); // Hardware-calibrated emerald accent

    let mut visuals = match mode {
        ThemeMode::Dark => {
            let mut v = Visuals::dark();
            v.panel_fill = Color32::from_rgb(15, 20, 28);
            v.window_fill = Color32::from_rgb(20, 26, 36);
            v.extreme_bg_color = Color32::from_rgb(11, 15, 22);
            v.faint_bg_color = Color32::from_rgb(23, 30, 42);
            v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(38, 48, 64));
            v.widgets.inactive.bg_fill = Color32::from_rgb(26, 34, 48);
            v.widgets.hovered.bg_fill = Color32::from_rgb(35, 46, 64);
            v
        }
        ThemeMode::Light => {
            let mut v = Visuals::light();
            v.panel_fill = Color32::from_rgb(248, 250, 252);
            v.window_fill = Color32::from_rgb(255, 255, 255);
            v.extreme_bg_color = Color32::from_rgb(241, 245, 249);
            v.faint_bg_color = Color32::from_rgb(241, 245, 249);
            v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(226, 232, 240));
            v.widgets.inactive.bg_fill = Color32::from_rgb(241, 245, 249);
            v.widgets.hovered.bg_fill = Color32::from_rgb(226, 232, 240);
            v
        }
    };

    visuals.selection.bg_fill = accent.linear_multiply(0.22);
    visuals.selection.stroke = Stroke::new(1.5, accent);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);
    style.visuals = visuals;

    ctx.set_style(style);
}
