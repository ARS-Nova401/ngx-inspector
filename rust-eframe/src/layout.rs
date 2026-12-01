mod game;
mod panels;

use game::{game_details, import_window, inspector, neural};
use panels::{monitor, onboarding, overlays, presets, settings};

use crate::{
    drs, gpu, nip, online, platform,
    scan::{Api, Game, Launcher, Risk},
    stage,
    state::{App, Event, GamePage, Page, Section, View},
    theme::Palette,
};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Layout, Rect, RichText, Stroke,
    Ui, Vec2,
};

pub fn render(ctx: &egui::Context, app: &mut App) {
    let palette = app.palette();
    let backdrop = app.backdrop_available && app.prefs.aero;
    let fill = |color: Color32| {
        if backdrop {
            color.gamma_multiply(0.94)
        } else {
            color
        }
    };
    egui::TopBottomPanel::top("nav")
        .exact_height(60.0)
        .frame(
            egui::Frame::new()
                .fill(fill(palette.nav))
                .inner_margin(egui::Margin::symmetric(20, 7)),
        )
        .show(ctx, |ui| navigation(ui, app, palette));
    if app.notice.is_some() {
        egui::TopBottomPanel::bottom("notice").show(ctx, |ui| {
            let (message, error) = app.notice.clone().unwrap();
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(if error { palette.warning } else { palette.text }, message);
                if ui.small_button("Dismiss").clicked() {
                    app.notice = None;
                }
            });
        });
    }
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(fill(palette.background)))
        .show(ctx, |ui| {
            let area = ui.max_rect();
            if !app.prefs.light {
                let mut mesh = egui::Mesh::default();
                let top_left = Color32::from_rgba_unmultiplied(25, 82, 105, 38);
                let top_right = Color32::from_rgba_unmultiplied(68, 96, 29, 34);
                mesh.colored_vertex(area.left_top(), top_left);
                mesh.colored_vertex(area.right_top(), top_right);
                mesh.colored_vertex(area.right_bottom(), Color32::TRANSPARENT);
                mesh.colored_vertex(area.left_bottom(), Color32::TRANSPARENT);
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(0, 2, 3);
                ui.painter().add(egui::Shape::mesh(mesh));
            }
            let width = (ui.available_width() - 48.0).clamp(275.0, 1390.0);
            let mut content = ui.max_rect();
            content.set_left(content.center().x - width / 2.0);
            content.set_right(content.left() + width);
            ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt((app.page as u8, app.selected.clone(), app.game_page as u8))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ui.add_space(24.0);
                        match app.page {
                            Page::Library => {
                                if let Some(game) = app.game().cloned() {
                                    game_screen(ui, app, &game, palette);
                                } else {
                                    library(ui, app, palette);
                                }
                            }
                            Page::Presets => presets(ui, app, palette),
                            Page::Monitor => monitor(ui, app, palette),
                            Page::Settings => settings(ui, app, palette),
                        }
                        ui.add_space(92.0);
                    });
            });
        });
    overlays(ctx, app, palette);
    if app.onboarding > 0 {
        onboarding(ctx, app, palette);
    }
    if app.show_import {
        import_window(ctx, app);
    }
}

fn action(ui: &mut Ui, text: &str, p: Palette) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .color(Color32::from_rgb(12, 21, 12))
                .strong(),
        )
        .fill(p.accent)
        .stroke(Stroke::NONE)
        .corner_radius(8),
    )
}

fn heading(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(34.0).strong());
}
fn muted(ui: &mut Ui, text: impl Into<String>, p: Palette) {
    ui.colored_label(p.muted, text.into());
}
fn panel(p: Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.stroke))
        .corner_radius(12)
        .inner_margin(egui::Margin::same(16))
}

fn navigation(ui: &mut Ui, app: &mut App, palette: Palette) {
    let width = ui.available_width();
    ui.horizontal_centered(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new((width - 428.0).max(190.0) / 2.0, 42.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("ngx-inspector").size(23.0).strong())
                            .frame(false),
                    )
                    .clicked()
                {
                    app.navigate(Page::Library);
                }
            },
        );
        for (page, label) in [
            (Page::Library, "Library"),
            (Page::Presets, "Online Presets"),
            (Page::Monitor, "GPU Monitor"),
            (Page::Settings, "Settings"),
        ] {
            let selected = app.page == page;
            let response = ui.add(
                egui::Button::new(
                    RichText::new(label)
                        .size(15.0)
                        .color(if selected {
                            palette.text
                        } else {
                            palette.muted
                        })
                        .strong(),
                )
                .frame(false),
            );
            if selected {
                let left = response.rect.left_bottom() + egui::vec2(11.0, -1.0);
                let right = response.rect.right_bottom() + egui::vec2(-11.0, -1.0);
                ui.painter()
                    .line_segment([left, right], Stroke::new(2.0_f32, palette.accent));
            }
            if response.clicked() {
                app.navigate(page);
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_enabled_ui(!app.busy("scan"), |ui| {
                if action(
                    ui,
                    if app.busy("scan") {
                        "Scanning…"
                    } else {
                        "Scan Games"
                    },
                    palette,
                )
                .clicked()
                {
                    app.scan_auto();
                }
            });
        });
    });
}

fn library(ui: &mut Ui, app: &mut App, p: Palette) {
    heading(ui, "Installed Games & Applications");
    let gpu = app.gpu().map_or_else(
        || {
            if app.gpu_error.is_some() {
                "GPU unavailable"
            } else {
                "Detecting GPU…"
            }
            .into()
        },
        |gpu| gpu.name.clone(),
    );
    let dpi = ui.ctx().native_pixels_per_point().unwrap_or(1.0) * 100.0;
    let dpi = if app.prefs.dpi == 0 {
        format!("{dpi:.0}% (Auto)")
    } else {
        format!("{}%", app.prefs.dpi)
    };
    muted(
        ui,
        format!("{} installations  ·  {gpu}  ·  DPI {dpi}", app.games.len()),
        p,
    );
    ui.add_space(7.0);
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        let search = egui::TextEdit::singleline(&mut app.filter)
            .hint_text("Search title, executable, launcher, or Steam App ID…");
        ui.add_sized([ui.available_width().clamp(220.0, 490.0), 34.0], search);
        egui::ComboBox::from_id_salt("api_filter")
            .selected_text(app.api.map_or("All Graphics APIs", Api::label))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut app.api, None, "All Graphics APIs");
                for api in Api::ALL {
                    ui.selectable_value(&mut app.api, Some(api), api.label());
                }
            });
        ui.toggle_value(&mut app.overrides_only, "Verified overrides only");
    });
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut app.launcher, None, "All Launchers");
        for launcher in Launcher::ALL {
            ui.selectable_value(&mut app.launcher, Some(launcher), launcher.label());
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut app.prefs.view, View::Grid, "Grid");
        ui.selectable_value(&mut app.prefs.view, View::List, "List");
        ui.selectable_value(&mut app.prefs.view, View::Detailed, "Detailed");
        ui.add_enabled_ui(!app.busy("scan"), |ui| {
            if ui.button("Scan Directory…").clicked() {
                app.scan_dir();
            }
            if ui.button("Add Application…").clicked() {
                app.add_exe();
            }
        });
    });
    ui.add_space(10.0);
    let query = app.filter.to_lowercase();
    let rows: Vec<_> = app
        .games
        .iter()
        .filter(|game| {
            app.launcher.is_none_or(|value| game.launcher == value)
                && app.api.is_none_or(|value| game.api == value)
                && (!app.overrides_only || is_managed(app, game))
                && (query.is_empty()
                    || game.title.to_lowercase().contains(&query)
                    || game.launcher.label().to_lowercase().contains(&query)
                    || game
                        .steam_id
                        .is_some_and(|id| id.to_string().contains(&query))
                    || game
                        .executables
                        .iter()
                        .any(|exe| exe.to_string_lossy().to_lowercase().contains(&query)))
        })
        .cloned()
        .collect();
    if rows.is_empty() {
        panel(p).show(ui, |ui| {
            ui.set_min_width((ui.available_width() - 34.0).max(150.0));
            let (title, text) = if app.busy("scan") {
                (
                    "Scanning installed games",
                    "Checking launcher manifests and installation folders.",
                )
            } else if app.games.is_empty() {
                (
                    "Your library is empty",
                    "Scan your launchers, choose an install folder, or add an executable.",
                )
            } else {
                (
                    "No matches",
                    "Change the search or filters to see more games.",
                )
            };
            ui.label(RichText::new(title).size(20.0).strong());
            muted(ui, text, p);
        });
    }
    if app.prefs.view == View::Grid {
        let cols = ((ui.available_width() + 16.0) / 258.0)
            .floor()
            .clamp(1.0, 5.0) as usize;
        let width = (ui.available_width() - 16.0 * (cols - 1) as f32) / cols as f32;
        let row_height = (width * 0.48).clamp(110.0, 170.0) + 145.0;
        for row in rows.chunks(cols) {
            let row_rect = Rect::from_min_size(
                ui.next_widget_position(),
                Vec2::new(ui.available_width(), row_height),
            );
            let loaded = ui.is_rect_visible(row_rect);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                for game in row {
                    game_card(ui, app, game, p, width, loaded);
                }
            });
            ui.add_space(10.0);
        }
    } else {
        for game in &rows {
            game_row(ui, app, game, p, app.prefs.view == View::Detailed);
        }
    }
}

fn is_managed(app: &App, game: &Game) -> bool {
    app.statuses.get(&game.id()) == Some(&true)
        || game
            .executables
            .iter()
            .map(|exe| crate::scan::path_key(exe))
            .any(|key| app.driver_overrides.get(&key) == Some(&true))
}

fn status(ui: &mut Ui, app: &App, game: &Game, p: Palette) {
    let (label, color) = if game.risk == Risk::Online {
        ("Multiplayer / anti-cheat", p.warning)
    } else if is_managed(app, game) {
        ("Override configured", p.accent_text())
    } else {
        ("Open to inspect overrides", p.muted)
    };
    ui.add(egui::Label::new(RichText::new(label).size(12.0).color(color)).truncate());
}

fn game_card(ui: &mut Ui, app: &mut App, game: &Game, p: Palette, width: f32, loaded: bool) {
    let texture = if loaded { app.artwork(game) } else { None };
    let accent = game
        .accent
        .map_or(p.accent, |[r, g, b]| Color32::from_rgb(r, g, b));
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.stroke))
        .corner_radius(12)
        .show(ui, |ui| {
            ui.set_width(width - 2.0);
            ui.set_max_width(width - 2.0);
            let (rect, hit) = ui.allocate_exact_size(
                Vec2::new(width - 2.0, (width * 0.48).clamp(110.0, 170.0)),
                egui::Sense::click(),
            );
            paint_cover(ui, rect, texture, game, p, accent);
            if hit.on_hover_text(&game.title).clicked() {
                app.open(game.id(), GamePage::Inspector);
            }
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(13, 5))
                .show(ui, |ui| {
                    ui.set_width((width - 28.0).max(140.0));
                    if ui
                        .add(
                            egui::Label::new(RichText::new(&game.title).size(19.0).strong())
                                .truncate()
                                .sense(egui::Sense::click()),
                        )
                        .on_hover_text(&game.title)
                        .clicked()
                    {
                        app.open(game.id(), GamePage::Inspector);
                    }
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "{}  ·  {}",
                                game.launcher.label(),
                                game.api.label()
                            ))
                            .size(13.0)
                            .color(p.muted),
                        )
                        .truncate(),
                    );
                    status(ui, app, game, p);
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Inspector").strong()).frame(false),
                            )
                            .clicked()
                        {
                            app.open(game.id(), GamePage::Inspector);
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("DLSS 5 Studio →")
                                            .size(13.0)
                                            .strong()
                                            .color(p.accent_text()),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                            {
                                app.open(game.id(), GamePage::Neural);
                            }
                        });
                    });
                });
        });
}

fn paint_cover(
    ui: &Ui,
    rect: Rect,
    texture: Option<egui::TextureHandle>,
    game: &Game,
    p: Palette,
    accent: Color32,
) {
    let painter = ui.painter().with_clip_rect(rect);
    if let Some(texture) = texture {
        let size = texture.size_vec2();
        let scale = (rect.width() / size.x).max(rect.height() / size.y);
        let uv = Vec2::new(
            rect.width() / (scale * size.x),
            rect.height() / (scale * size.y),
        );
        painter.image(
            texture.id(),
            rect,
            Rect::from_center_size(egui::pos2(0.5, 0.5), uv),
            Color32::WHITE,
        );
    } else {
        let c = Color32::from_rgb;
        painter.rect_filled(
            rect,
            CornerRadius {
                nw: 11,
                ne: 11,
                sw: 0,
                se: 0,
            },
            c(20, 36, 52),
        );
        painter.circle_filled(
            rect.right_top() - egui::vec2(22.0, -18.0),
            rect.height() * 0.85,
            accent.gamma_multiply(0.23),
        );
        let points = vec![
            rect.left_bottom(),
            rect.left_center() + egui::vec2(rect.width() * 0.51, 22.0),
            rect.right_top(),
            rect.right_bottom(),
        ];
        painter.add(egui::Shape::convex_polygon(
            points,
            c(16, 49, 53),
            Stroke::NONE,
        ));
        painter.text(
            rect.left_top() + egui::vec2(14.0, 13.0),
            Align2::LEFT_TOP,
            game.launcher.label(),
            FontId::new(11.0, FontFamily::Monospace),
            Color32::from_rgb(184, 203, 222),
        );
        let image = game
            .executables
            .first()
            .and_then(|exe| exe.file_name())
            .map(|exe| exe.to_string_lossy())
            .unwrap_or_default();
        painter.text(
            rect.left_bottom() + egui::vec2(14.0, -13.0),
            Align2::LEFT_BOTTOM,
            image,
            FontId::new(12.0, FontFamily::Monospace),
            if p.background.r() < 128 {
                p.muted
            } else {
                Color32::LIGHT_GRAY
            },
        );
    }
}

fn game_row(ui: &mut Ui, app: &mut App, game: &Game, p: Palette, detailed: bool) {
    let visible = ui.is_rect_visible(Rect::from_min_size(
        ui.next_widget_position(),
        egui::vec2(ui.available_width(), 88.0),
    ));
    let texture = if visible { app.artwork(game) } else { None };
    panel(p).show(ui, |ui| {
        ui.horizontal(|ui| {
            let (rect, hit) = ui.allocate_exact_size(egui::vec2(119.0, 54.0), egui::Sense::click());
            paint_cover(ui, rect, texture, game, p, p.accent);
            if hit.clicked() {
                app.open(game.id(), GamePage::Inspector);
            }
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 248.0).max(190.0));
                if ui
                    .add(
                        egui::Label::new(RichText::new(&game.title).size(17.0).strong())
                            .truncate()
                            .sense(egui::Sense::click()),
                    )
                    .clicked()
                {
                    app.open(game.id(), GamePage::Inspector);
                }
                muted(
                    ui,
                    format!("{}  ·  {}", game.launcher.label(), game.api.label()),
                    p,
                );
                if detailed {
                    let exe = game
                        .executables
                        .first()
                        .map(|file| file.display().to_string())
                        .unwrap_or_default();
                    ui.add(
                        egui::Label::new(RichText::new(&exe).color(p.muted).monospace().small())
                            .truncate(),
                    )
                    .on_hover_text(exe);
                    status(ui, app, game, p);
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("DLSS 5 Studio").clicked() {
                    app.open(game.id(), GamePage::Neural);
                }
                if ui.button("Inspector").clicked() {
                    app.open(game.id(), GamePage::Inspector);
                }
            });
        });
    });
}

fn game_screen(ui: &mut Ui, app: &mut App, game: &Game, p: Palette) {
    if ui.button("← Library").clicked() {
        app.navigate(Page::Library);
        return;
    }
    heading(ui, &game.title);
    ui.horizontal_wrapped(|ui| {
        muted(
            ui,
            format!("{}  ·  {}", game.launcher.label(), game.api.label()),
            p,
        );
        if game.risk == Risk::Online {
            ui.colored_label(p.warning, &game.risk_source);
        }
    });
    let mut exe = app.exe.clone();
    egui::ComboBox::from_label("Executable")
        .selected_text(
            exe.as_ref()
                .and_then(|item| item.file_name())
                .map(|item| item.to_string_lossy())
                .unwrap_or_default(),
        )
        .show_ui(ui, |ui| {
            for item in &game.executables {
                let label = item
                    .strip_prefix(&game.root)
                    .unwrap_or(item)
                    .display()
                    .to_string();
                ui.selectable_value(&mut exe, Some(item.clone()), label);
            }
        });
    if exe != app.exe {
        if let Some(exe) = exe {
            app.select_exe(exe);
        }
    }
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut app.game_page, GamePage::Inspector, "Profile Inspector");
        ui.selectable_value(&mut app.game_page, GamePage::Neural, "DLSS 5 Studio");
        ui.selectable_value(&mut app.game_page, GamePage::Details, "Game Details");
    });
    ui.separator();
    match app.game_page {
        GamePage::Inspector => inspector(ui, app, game, p),
        GamePage::Neural => neural(ui, app, game, p),
        GamePage::Details => game_details(ui, app, game, p),
    }
}
