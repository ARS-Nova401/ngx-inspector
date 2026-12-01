mod game;
mod panels;

use game::{game_details, import_window, inspector, neural};
use panels::{monitor, onboarding, overlays, settings};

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
                let top_left = Color32::from_rgba_unmultiplied(18, 62, 88, 42);
                let top_right = Color32::from_rgba_unmultiplied(48, 65, 24, 35);
                mesh.colored_vertex(area.left_top(), top_left);
                mesh.colored_vertex(area.right_top(), top_right);
                mesh.colored_vertex(area.right_bottom(), Color32::TRANSPARENT);
                mesh.colored_vertex(area.left_bottom(), Color32::TRANSPARENT);
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(0, 2, 3);
                ui.painter().add(egui::Shape::mesh(mesh));
            }
            let cap = if app.page == Page::Library && app.selected.is_none() {
                1560.0
            } else {
                1830.0
            };
            let width = (ui.available_width() - 40.0).clamp(275.0, cap);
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
    if app.directory_dialog {
        directory_window(ctx, app, palette);
    }
}

fn directory_window(ctx: &egui::Context, app: &mut App, p: Palette) {
    let mut open = true;
    egui::Window::new("Scan an installation folder")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            muted(
                ui,
                "Browse This PC or paste the full path to a game folder.",
                p,
            );
            ui.add(
                egui::TextEdit::singleline(&mut app.directory_path)
                    .desired_width(420.0)
                    .hint_text(r"D:\Games\My game"),
            );
            if app
                .notice
                .as_ref()
                .is_some_and(|(message, _)| message.starts_with("Enter an existing"))
            {
                ui.colored_label(p.warning, "Enter an existing absolute folder path.");
            }
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!app.busy("scan"), egui::Button::new("Browse…"))
                    .clicked()
                {
                    app.browse_dir();
                }
                ui.add_enabled_ui(
                    !app.busy("scan") && !app.directory_path.trim().is_empty(),
                    |ui| {
                        if action(ui, "Scan Folder", p).clicked() {
                            app.scan_typed_path();
                        }
                    },
                );
            });
        });
    if !open {
        app.directory_dialog = false;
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
    ui.label(RichText::new(text).font(FontId::new(32.0, FontFamily::Name("heading".into()))));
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
            Vec2::new((width - 310.0).max(170.0) / 2.0, 42.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_width((width - 310.0).max(170.0) / 2.0);
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("ngx-inspector")
                                .font(FontId::new(21.0, FontFamily::Name("heading".into()))),
                        )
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
    let width = ui.available_width();
    let gpu = app.gpu().map_or_else(
        || {
            if app.gpu_error.is_some() {
                "GPU unavailable".into()
            } else {
                "Detecting GPU…".into()
            }
        },
        |gpu| gpu.name.clone(),
    );
    let native_dpi = ui.ctx().native_pixels_per_point().unwrap_or(1.0) * 100.0;
    let dpi = if app.prefs.dpi == 0 {
        format!("{native_dpi:.0}% (Auto)")
    } else {
        format!("{}%", app.prefs.dpi)
    };
    let count = app.games.len();
    let title = |ui: &mut Ui| {
        heading(ui, "Installed Games & Applications");
        muted(
            ui,
            format!("{count} installations  ·  {gpu}  ·  DPI {dpi}"),
            p,
        );
    };
    if width > 930.0 {
        ui.allocate_ui_with_layout(
            Vec2::new(width, 65.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(width - 510.0, 60.0),
                    Layout::top_down(Align::Min),
                    title,
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    library_actions(ui, app)
                });
            },
        );
    } else {
        title(ui);
        ui.horizontal_wrapped(|ui| library_actions(ui, app));
    }
    ui.add_space(7.0);
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        let search = egui::TextEdit::singleline(&mut app.filter)
            .hint_text("Search title, executable, launcher, or Steam App ID…")
            .margin(egui::Margin::symmetric(10, 7));
        ui.add_sized([width.clamp(220.0, 480.0), 35.0], search);
        let filters = |ui: &mut Ui, app: &mut App| {
            ui.toggle_value(&mut app.overrides_only, "DLSS Overrides Only");
            egui::ComboBox::from_id_salt("api_filter")
                .selected_text(app.api.map_or("All Graphics APIs", Api::label))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut app.api, None, "All Graphics APIs");
                    for api in Api::ALL {
                        ui.selectable_value(&mut app.api, Some(api), api.label());
                    }
                });
        };
        if width > 820.0 {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| filters(ui, app));
        } else {
            filters(ui, app);
        }
    });
    ui.horizontal_wrapped(|ui| {
        if chip(ui, "All Launchers", app.launcher.is_none(), p).clicked() {
            app.launcher = None;
        }
        for launcher in Launcher::ALL {
            if chip(ui, launcher.label(), app.launcher == Some(launcher), p).clicked() {
                app.launcher = Some(launcher);
            }
        }
    });
    ui.add_space(13.0);
    let query = app.filter.to_lowercase();
    let rows: Vec<_> = app
        .games
        .iter()
        .filter(|game| {
            app.launcher.is_none_or(|value| game.launcher == value)
                && app.api.is_none_or(|value| app.effective_api(game) == value)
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
        let cols = ((ui.available_width() + 20.0) / 290.0)
            .floor()
            .clamp(1.0, 4.0) as usize;
        let width = (ui.available_width() - 20.0 * (cols - 1) as f32) / cols as f32;
        let row_height = (width * 0.48).clamp(110.0, 170.0) + 145.0;
        for row in rows.chunks(cols) {
            let row_rect = Rect::from_min_size(
                ui.next_widget_position(),
                Vec2::new(ui.available_width(), row_height),
            );
            let loaded = ui.is_rect_visible(row_rect);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 20.0;
                for game in row {
                    ui.allocate_ui_with_layout(
                        Vec2::new(width, row_height),
                        Layout::top_down(Align::Min),
                        |ui| game_card(ui, app, game, p, width, loaded),
                    );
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

fn library_actions(ui: &mut Ui, app: &mut App) {
    ui.add_enabled_ui(!app.busy("scan"), |ui| {
        if ui.button("Scan Directories…").clicked() {
            app.scan_dir();
        }
        if ui.button("Add Application…").clicked() {
            app.add_exe();
        }
    });
    ui.horizontal(|ui| {
        for (view, label) in [
            (View::Grid, "Grid"),
            (View::List, "List"),
            (View::Detailed, "Detailed"),
        ] {
            ui.selectable_value(&mut app.prefs.view, view, label);
        }
    });
}

fn chip(ui: &mut Ui, text: &str, active: bool, p: Palette) -> egui::Response {
    let fill = if active {
        Color32::from_rgb(235, 240, 249)
    } else {
        p.field
    };
    let color = if active {
        Color32::from_rgb(16, 25, 42)
    } else {
        p.muted
    };
    ui.add(
        egui::Button::new(RichText::new(text).color(color).strong())
            .fill(fill)
            .stroke(Stroke::NONE)
            .corner_radius(6),
    )
}

fn is_managed(app: &App, game: &Game) -> bool {
    app.detected_for(game)
        .is_some_and(|disk| disk.stack().is_some() || disk.external_backup)
        || app.statuses.get(&game.id()) == Some(&true)
        || game
            .executables
            .iter()
            .map(|exe| crate::scan::path_key(exe))
            .any(|key| app.driver_overrides.get(&key) == Some(&true))
}

fn status(ui: &mut Ui, app: &App, game: &Game, p: Palette) {
    let (label, color) = if game.risk == Risk::Online {
        ("Multiplayer / anti-cheat", p.warning)
    } else if let Some(method) = app.detected_for(game).and_then(|disk| disk.stack()) {
        ui.add(
            egui::Label::new(
                RichText::new(format!("Files detected · {method}"))
                    .size(12.0)
                    .color(p.accent_text()),
            )
            .truncate(),
        );
        return;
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
                                app.effective_api(game).label()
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
                    format!(
                        "{}  ·  {}",
                        game.launcher.label(),
                        app.effective_api(game).label()
                    ),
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

fn game_screen(ui: &mut Ui, app: &mut App, game: &Game, mut p: Palette) {
    if let Some([r, g, b]) = game.accent {
        p.accent = Color32::from_rgb(r, g, b);
    }
    let mut back = false;
    let mut switch = None;
    ui.horizontal(|ui| {
        back = ui.button("←  Back to Game Library").clicked();
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            egui::ComboBox::from_id_salt("switch_game")
                .width(270.0)
                .selected_text(&game.title)
                .show_ui(ui, |ui| {
                    for other in &app.games {
                        if ui
                            .selectable_label(other.id() == game.id(), &other.title)
                            .clicked()
                            && other.id() != game.id()
                        {
                            switch = Some(other.id());
                        }
                    }
                });
            muted(ui, "Switch Game", p);
        });
    });
    if back {
        app.navigate(Page::Library);
        return;
    }
    if let Some(id) = switch {
        app.open(id, app.game_page);
        return;
    }
    ui.add_space(13.0);

    let width = ui.available_width();
    let texture = app.artwork(game);
    let mut selected_exe = app.exe.clone();
    panel(p)
        .stroke(Stroke::new(1.0_f32, p.accent_text().gamma_multiply(0.42)))
        .show(ui, |ui| {
            ui.set_min_width((width - 34.0).max(240.0));
            ui.set_max_width((width - 34.0).max(240.0));
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 20.0;
                if width > 750.0 {
                    let w = (width * 0.235).clamp(195.0, 330.0);
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(w, w * 0.46), egui::Sense::hover());
                    paint_cover(ui, rect, texture, game, p, p.accent);
                }
                ui.vertical(|ui| {
                    ui.add_space(3.0);
                    heading(ui, &game.title);
                    let disk = app.installation();
                    let mut facts = vec![game.launcher.label(), app.effective_api(game).label()];
                    if let Some(disk) = disk {
                        facts.push(disk.architecture());
                        if disk.dlls(online::Component::Sr).next().is_some() {
                            facts.push("DLSS Super Resolution present");
                        }
                    }
                    muted(ui, facts.join("  ·  "), p);
                    if game.risk == Risk::Online {
                        ui.colored_label(p.warning, &game.risk_source);
                    }
                    if let Some(exe) = &app.exe {
                        ui.add(
                            egui::Label::new(
                                RichText::new(exe.display().to_string())
                                    .monospace()
                                    .small()
                                    .color(p.muted),
                            )
                            .truncate(),
                        );
                    }
                    ui.horizontal_wrapped(|ui| {
                        if game.executables.len() > 1 {
                            egui::ComboBox::from_id_salt("game_executable")
                                .selected_text(
                                    selected_exe
                                        .as_ref()
                                        .and_then(|exe| exe.file_name())
                                        .map(|name| name.to_string_lossy())
                                        .unwrap_or_default(),
                                )
                                .show_ui(ui, |ui| {
                                    for item in &game.executables {
                                        ui.selectable_value(
                                            &mut selected_exe,
                                            Some(item.clone()),
                                            item.strip_prefix(&game.root)
                                                .unwrap_or(item)
                                                .display()
                                                .to_string(),
                                        );
                                    }
                                });
                        }
                        for (tab, text) in [
                            (GamePage::Inspector, "Profile Inspector"),
                            (GamePage::Neural, "DLSS 5 Studio"),
                            (GamePage::Details, "Artwork & Details"),
                        ] {
                            if tab == app.game_page {
                                action(ui, text, p);
                            } else if ui.button(text).clicked() {
                                app.game_page = tab;
                            }
                        }
                    });
                });
            });
        });
    if selected_exe != app.exe {
        if let Some(exe) = selected_exe {
            app.select_exe(exe);
        }
    }
    ui.add_space(12.0);

    if app.game_page == GamePage::Inspector && width > 1080.0 {
        let sidebar = 226.0;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(sidebar, 475.0),
                Layout::top_down(Align::Min),
                |ui| {
                    panel(p).show(ui, |ui| {
                        ui.set_width(sidebar - 34.0);
                        ui.label(RichText::new("Game Profiles").strong());
                        egui::ScrollArea::vertical()
                            .id_salt("inspector_library")
                            .max_height(435.0)
                            .show(ui, |ui| {
                                let mut requested = None;
                                for item in &app.games {
                                    if ui
                                        .add(
                                            egui::Button::selectable(
                                                item.id() == game.id(),
                                                &item.title,
                                            )
                                            .truncate(),
                                        )
                                        .on_hover_text(&item.title)
                                        .clicked()
                                    {
                                        requested = Some(item.id());
                                    }
                                }
                                if let Some(id) = requested {
                                    if id != game.id() {
                                        app.open(id, GamePage::Inspector);
                                    }
                                }
                            });
                    })
                },
            );
            ui.vertical(|ui| {
                ui.set_width((width - sidebar - 12.0).max(460.0));
                inspector(ui, app, game, p);
            });
        });
    } else {
        match app.game_page {
            GamePage::Inspector => inspector(ui, app, game, p),
            GamePage::Neural => neural(ui, app, game, p),
            GamePage::Details => game_details(ui, app, game, p),
        }
    }
}
