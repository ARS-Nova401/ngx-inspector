use crate::state::{
    AppState, DpiScale, GameTab, LibraryLayout, SettingsCategory, ThemeMode, ViewMode,
};
use eframe::egui::{self, RichText, ScrollArea};

pub fn render_workspace(ctx: &egui::Context, state: &mut AppState) {
    egui::TopBottomPanel::top("top_bar")
        .exact_height(48.0)
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                if ui.button(RichText::new("ngx-inspector").strong()).clicked() {
                    state.in_settings = false;
                    state.selected_game_idx = None;
                }
                ui.separator();
                if ui.selectable_label(!state.in_settings, "Library").clicked() {
                    state.in_settings = false;
                }
                if ui.selectable_label(state.in_settings, "Settings").clicked() {
                    state.in_settings = true;
                }
            });
        });

    if state.in_settings {
        render_settings_window(ctx, state);
    } else if let Some(idx) = state.selected_game_idx {
        render_dedicated_game_page(ctx, state, idx);
    } else {
        render_game_library(ctx, state);
    }
}

fn render_game_library(ctx: &egui::Context, state: &mut AppState) {
    egui::CentralPanel::default().show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.heading("Detected Games");
            ui.separator();
            ui.selectable_value(&mut state.library_layout, LibraryLayout::Grid, "Grid View");
            ui.selectable_value(&mut state.library_layout, LibraryLayout::List, "List View");
            ui.selectable_value(&mut state.library_layout, LibraryLayout::Detailed, "Detailed");
        });
        ui.separator();

        ScrollArea::vertical().show(ui, |ui| match state.library_layout {
            LibraryLayout::Grid => {
                ui.horizontal_wrapped(|ui| {
                    for (idx, game) in state.games.iter().enumerate() {
                        if ui
                            .add_sized([220.0, 120.0], egui::Button::new(&game.title))
                            .clicked()
                        {
                            state.selected_game_idx = Some(idx);
                        }
                    }
                });
            }
            LibraryLayout::List | LibraryLayout::Detailed => {
                for (idx, game) in state.games.iter().enumerate() {
                    if ui
                        .selectable_label(false, format!("{} ({})", game.title, game.executable))
                        .clicked()
                    {
                        state.selected_game_idx = Some(idx);
                    }
                }
            }
        });
    });
}

fn render_dedicated_game_page(ctx: &egui::Context, state: &mut AppState, idx: usize) {
    egui::CentralPanel::default().show(ctx, |ui| {
        if ui.button("← Back to Library").clicked() {
            state.selected_game_idx = None;
            return;
        }
        if let Some(game) = state.games.get_mut(idx) {
            ui.heading(&game.title);
            ui.horizontal(|ui| {
                ui.selectable_value(
                    &mut state.active_game_tab,
                    GameTab::NvidiaInspector,
                    "NVIDIA Profile Inspector",
                );
                // Separate standalone category for DLSS 5 Neural Rendering
                ui.selectable_value(
                    &mut state.active_game_tab,
                    GameTab::Dlss5NeuralRendering,
                    "DLSS 5 Neural Rendering",
                );
                ui.selectable_value(
                    &mut state.active_game_tab,
                    GameTab::ArtworkAndTheme,
                    "Artwork & Theme",
                );
            });
            ui.separator();

            match state.active_game_tab {
                GameTab::NvidiaInspector => {
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut state.view_mode, ViewMode::Basic, "Basic");
                        ui.selectable_value(&mut state.view_mode, ViewMode::Advanced, "Advanced");
                    });
                    ui.label("Per-executable NVIDIA DRS overrides: Smooth Motion, NGX Forced Presets, VRR, and AA.");
                }
                GameTab::Dlss5NeuralRendering => {
                    if game.is_multiplayer && !game.mp_override_unlocked {
                        ui.colored_label(
                            egui::Color32::from_rgb(220, 38, 38),
                            "Multiplayer anti-cheat detected: DLL injection is blocked until multi-step confirmation.",
                        );
                    } else {
                        ui.checkbox(&mut game.dlss5_enabled, "Enable DLSS 5 Neural Rendering");
                        ui.add(
                            egui::Slider::new(&mut game.neural_scale_pct, 50..=100)
                                .text("OptiScaler Neural Model Resolution (%)"),
                        );
                    }
                }
                GameTab::ArtworkAndTheme => {
                    ui.label("Steam API capsule artwork & custom cover override.");
                }
            }
        }
    });
}

fn render_settings_window(ctx: &egui::Context, state: &mut AppState) {
    egui::SidePanel::left("settings_categories")
        .default_width(230.0)
        .show(ctx, |ui| {
            ui.heading("Settings");
            ui.separator();
            ui.selectable_value(
                &mut state.settings_category,
                SettingsCategory::DlssDownloads,
                "DLSS Downloads",
            );
            ui.selectable_value(
                &mut state.settings_category,
                SettingsCategory::DpiAndTheme,
                "DPI & Theme",
            );
            ui.selectable_value(
                &mut state.settings_category,
                SettingsCategory::GameScanner,
                "Game Scanner",
            );
            ui.selectable_value(
                &mut state.settings_category,
                SettingsCategory::HardwareAndPortable,
                "GPU & Portable Mode",
            );
            ui.selectable_value(
                &mut state.settings_category,
                SettingsCategory::EframeSource,
                "eframe Source",
            );
        });

    egui::CentralPanel::default().show(ctx, |ui| match state.settings_category {
        SettingsCategory::DlssDownloads => {
            ui.heading("DLSS Online Repository & Local Cache");
            for item in &mut state.dlss_catalog {
                ui.horizontal(|ui| {
                    ui.monospace(&item.binary_name);
                    ui.label(&item.version);
                    if ui
                        .button(if item.cached_locally { "Cached" } else { "Download" })
                        .clicked()
                    {
                        item.cached_locally = true;
                    }
                });
            }
        }
        SettingsCategory::DpiAndTheme => {
            ui.heading("Automatic High-DPI & Aero Theme");
            egui::ComboBox::from_label("High-DPI Scale")
                .selected_text(state.dpi_scale.label())
                .show_ui(ui, |ui| {
                    for preset in DpiScale::ALL {
                        ui.selectable_value(&mut state.dpi_scale, preset, preset.label());
                    }
                });
            ui.horizontal(|ui| {
                ui.selectable_value(&mut state.theme, ThemeMode::Light, "Light");
                ui.selectable_value(&mut state.theme, ThemeMode::Dark, "Dark");
            });
        }
        _ => {
            ui.label("Configure launcher scan directories, RTX 30/40/50 hardware profile, or portable .exe mode.");
        }
    });
}
