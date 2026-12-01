use crate::state::{DarkVariant, ThemeMode};
use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};

/// Applies calibrated Light or customizable Dark visuals (Obsidian, Aero Slate, Warm Graphite).
pub fn apply_visuals(ctx: &egui::Context, mode: ThemeMode, dark_variant: DarkVariant) {
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.window_margin = egui::Margin::same(16);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);

    let accent = Color32::from_rgb(101, 163, 13); // Hardware-calibrated lime-emerald accent

    let mut visuals = match mode {
        ThemeMode::Dark => {
            let mut v = Visuals::dark();
            match dark_variant {
                DarkVariant::Obsidian => {
                    v.panel_fill = Color32::from_rgb(9, 11, 16);
                    v.window_fill = Color32::from_rgb(13, 16, 23);
                    v.extreme_bg_color = Color32::from_rgb(5, 7, 11);
                    v.faint_bg_color = Color32::from_rgb(17, 21, 30);
                    v.widgets.noninteractive.bg_stroke =
                        Stroke::new(1.0_f32, Color32::from_rgb(30, 38, 52));
                    v.widgets.inactive.bg_fill = Color32::from_rgb(20, 25, 36);
                    v.widgets.hovered.bg_fill = Color32::from_rgb(30, 38, 54);
                }
                DarkVariant::AeroSlate => {
                    v.panel_fill = Color32::from_rgb(15, 20, 28);
                    v.window_fill = Color32::from_rgb(20, 26, 36);
                    v.extreme_bg_color = Color32::from_rgb(11, 15, 22);
                    v.faint_bg_color = Color32::from_rgb(23, 30, 42);
                    v.widgets.noninteractive.bg_stroke =
                        Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 64));
                    v.widgets.inactive.bg_fill = Color32::from_rgb(26, 34, 48);
                    v.widgets.hovered.bg_fill = Color32::from_rgb(35, 46, 64);
                }
                DarkVariant::WarmGraphite => {
                    v.panel_fill = Color32::from_rgb(22, 22, 26);
                    v.window_fill = Color32::from_rgb(28, 28, 33);
                    v.extreme_bg_color = Color32::from_rgb(16, 16, 19);
                    v.faint_bg_color = Color32::from_rgb(33, 33, 39);
                    v.widgets.noninteractive.bg_stroke =
                        Stroke::new(1.0_f32, Color32::from_rgb(52, 52, 60));
                    v.widgets.inactive.bg_fill = Color32::from_rgb(38, 38, 45);
                    v.widgets.hovered.bg_fill = Color32::from_rgb(48, 48, 58);
                }
            }
            v
        }
        ThemeMode::Light => {
            let mut v = Visuals::light();
            v.panel_fill = Color32::from_rgb(248, 250, 252);
            v.window_fill = Color32::from_rgb(255, 255, 255);
            v.extreme_bg_color = Color32::from_rgb(241, 245, 249);
            v.faint_bg_color = Color32::from_rgb(241, 245, 249);
            v.widgets.noninteractive.bg_stroke =
                Stroke::new(1.0_f32, Color32::from_rgb(203, 213, 225));
            v.widgets.inactive.bg_fill = Color32::from_rgb(241, 245, 249);
            v.widgets.hovered.bg_fill = Color32::from_rgb(226, 232, 240);
            v
        }
    };

    visuals.selection.bg_fill = accent.linear_multiply(0.24);
    visuals.selection.stroke = Stroke::new(1.5_f32, accent);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
    style.visuals = visuals;

    ctx.set_style(style);
}
