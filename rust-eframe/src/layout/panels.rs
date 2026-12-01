use super::*;

pub(super) fn settings(ui: &mut Ui, app: &mut App, p: Palette) {
    let sections = [
        (
            Section::Downloads,
            "DLSS & Dependencies",
            "NVIDIA SDK, offline cache & mods",
        ),
        (
            Section::Overlays,
            "GPU, Overlays & Mode",
            "Hardware guidance and telemetry",
        ),
        (
            Section::Appearance,
            "DPI, Aero & Theme",
            "Display scaling and colors",
        ),
        (
            Section::Library,
            "Game Scanner",
            "Launchers and custom paths",
        ),
        (
            Section::Updates,
            "App Updates",
            "Native Windows release channel",
        ),
        (Section::Source, "eframe Source", "Native Rust crate files"),
    ];
    let width = ui.available_width();
    if width > 850.0 {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            ui.vertical(|ui| {
                ui.set_width(235.0);
                heading(ui, "Settings");
                ui.add_space(8.0);
                for (id, name, hint) in sections {
                    let selected = app.section == id;
                    let card = egui::Frame::new()
                        .fill(if selected {
                            p.surface
                        } else {
                            Color32::TRANSPARENT
                        })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if selected {
                                p.stroke
                            } else {
                                Color32::TRANSPARENT
                            },
                        ))
                        .corner_radius(10)
                        .inner_margin(egui::Margin::symmetric(12, 6));
                    card.show(ui, |ui| {
                        ui.set_width(211.0);
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(name)
                                        .color(if selected { p.text } else { p.muted })
                                        .strong(),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            app.section = id;
                        }
                        muted(ui, hint, p);
                    });
                }
                ui.add_space(10.0);
                if ui.button("Quick Walkthrough").clicked() {
                    app.onboarding = 1;
                }
            });
            ui.vertical(|ui| {
                ui.set_width(width - 259.0);
                settings_content(ui, app, p);
            });
        });
    } else {
        heading(ui, "Settings");
        ui.horizontal_wrapped(|ui| {
            for (id, name, _) in sections {
                ui.selectable_value(&mut app.section, id, name);
            }
        });
        settings_content(ui, app, p);
        if ui.button("Quick Walkthrough").clicked() {
            app.onboarding = 1;
        }
    }
}

fn settings_content(ui: &mut Ui, app: &mut App, p: Palette) {
    match app.section {
        Section::Appearance => {
            panel(p).show(ui, |ui| appearance(ui, app, p));
        }
        Section::Downloads => downloads(ui, app, p),
        Section::Library => {
            panel(p).show(ui, |ui| {
                ui.set_min_width((ui.available_width() - 34.0).max(200.0));
                ui.label(RichText::new("Game Scanner").size(23.0).strong());
                ui.checkbox(
                    &mut app.prefs.scan_at_launch,
                    "Scan installed games when the app opens",
                );
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(!app.busy("scan"), egui::Button::new("Add scan directory…"))
                        .clicked()
                    {
                        app.scan_dir();
                    }
                    ui.add_enabled_ui(!app.busy("scan"), |ui| {
                        if action(ui, "Scan Games", p).clicked() {
                            app.scan_auto();
                        }
                    });
                });
                ui.separator();
                scan_roots(ui, app, p, true);
            });
        }
        Section::Overlays => {
            panel(p).show(ui, |ui| {
                ui.label(RichText::new("In-app overlays").size(21.0).strong());
                ui.checkbox(&mut app.prefs.gpu_overlay, "Show live NVIDIA GPU metrics");
                ui.checkbox(&mut app.prefs.dlss_overlay, "Show verified DLSS override status");
                ui.checkbox(&mut app.prefs.advanced, "Advanced inspector by default");
                muted(ui, "Override status reflects driver readback and managed game files. Check the game to confirm rendering.", p);
            });
        }
        Section::Source => source(ui, app, p),
        Section::Updates => updates(ui, app, p),
    }
    ui.add_space(8.0);
    muted(
        ui,
        format!(
            "{} · {}",
            if app.installed {
                "Installed"
            } else {
                "Portable"
            },
            app.data.display()
        ),
        p,
    );
}

fn updates(ui: &mut Ui, app: &mut App, p: Palette) {
    use crate::update::{self, Status};
    let width = ui.available_width();
    panel(p).show(ui, |ui| {
        ui.set_min_width((width - 34.0).max(220.0));
        ui.label(RichText::new("App Updates").size(23.0).strong());
        muted(
            ui,
            format!("Installed v{}  ·  {}", update::VERSION, update::BRANCH),
            p,
        );
        ui.checkbox(
            &mut app.prefs.check_app_updates,
            "Check for app updates on startup",
        );
        ui.separator();
        if app.busy("app_update") {
            ui.horizontal(|ui| {
                ui.spinner();
                muted(ui, "Checking the native Windows release channel…", p);
            });
        } else {
            match &app.app_update {
                Some(Ok(Status::Available { version, url })) => {
                    ui.label(
                        RichText::new(format!("v{version} is available"))
                            .color(p.accent_text())
                            .strong(),
                    );
                    ui.hyperlink_to("Open release and downloads", url);
                }
                Some(Ok(Status::Current)) => {
                    muted(ui, "You are up to date on the native channel.", p)
                }
                Some(Ok(Status::Missing)) => muted(
                    ui,
                    "No releases have been published on this channel yet.",
                    p,
                ),
                Some(Err(error)) => {
                    ui.colored_label(p.warning, format!("Update check failed. {error}"));
                }
                None => {}
            }
            if action(ui, "Check for Updates", p).clicked() {
                app.check_updates();
            }
        }
    });
}

fn appearance(ui: &mut Ui, app: &mut App, p: Palette) {
    ui.label(RichText::new("Appearance").size(21.0).strong());
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut app.prefs.light, false, "Dark");
        ui.selectable_value(&mut app.prefs.light, true, "Light");
        ui.color_edit_button_srgb(&mut app.prefs.accent);
        ui.label("Accent color");
    });
    if !app.prefs.light {
        ui.horizontal_wrapped(|ui| {
            for (value, label) in [(0, "Aero Slate"), (1, "Graphite"), (2, "OLED Black")] {
                ui.selectable_value(&mut app.prefs.dark_variant, value, label);
            }
        });
    }
    ui.add_enabled_ui(app.prefs.light || app.prefs.dark_variant == 0, |ui| {
        ui.checkbox(&mut app.prefs.aero, "Windows Aero backdrop");
    });
    if app.uses_aero() && !app.backdrop_available {
        muted(
            ui,
            "This version of Windows is using the solid backdrop.",
            p,
        );
    }
    ui.separator();
    ui.label(RichText::new("Display scaling").size(19.0).strong());
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut app.prefs.dpi, 0, "Auto (Windows)");
        for scale in [100, 125, 150, 175, 200] {
            ui.selectable_value(&mut app.prefs.dpi, scale, format!("{scale}%"));
        }
    });
    let dpi = ui.ctx().native_pixels_per_point().unwrap_or(1.0) * 100.0;
    muted(ui, format!("Current monitor scale {dpi:.0}%"), p);
}

fn gpu_prefs(ui: &mut Ui, app: &mut App, p: Palette) {
    ui.label(RichText::new("GPU presets").size(21.0).strong());
    ui.checkbox(&mut app.prefs.gpu_preset, "Show RTX series guidance");
    ui.add_enabled_ui(app.prefs.gpu_preset, |ui| {
        egui::ComboBox::from_id_salt("gpu_preset_series")
            .selected_text(app.prefs.series.label())
            .show_ui(ui, |ui| {
                for option in [
                    gpu::Series::Auto,
                    gpu::Series::Rtx30,
                    gpu::Series::Rtx40,
                    gpu::Series::Rtx50,
                ] {
                    ui.selectable_value(&mut app.prefs.series, option, option.label());
                }
            });
    });
    if let Some(gpu) = app.gpu() {
        muted(ui, &gpu.name, p);
    }
}

fn downloads(ui: &mut Ui, app: &mut App, p: Palette) {
    let width = ui.available_width();
    panel(p).show(ui, |ui| {
        ui.set_min_width((width - 34.0).max(200.0));
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Official NVIDIA DLSS Releases").size(23.0).strong());
                ui.hyperlink_to("NVIDIA/DLSS on GitHub", "https://github.com/NVIDIA/DLSS/releases");
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add_enabled(!app.busy("releases"), egui::Button::new("Check NVIDIA Releases")).clicked() { app.refresh(); }
                if app.busy("releases") { ui.spinner(); }
            });
        });
        ui.separator();
        ui.checkbox(&mut app.prefs.weekly, "Check releases weekly while ngx-inspector runs");
        muted(ui, "Each entry lists the SDK release. Cached DLLs also show their actual Windows file version.", p);
        if app.selected.is_some() && ui.button("Return to DLSS 5 Studio").clicked() { app.page = Page::Library; }
    });
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut app.download_filter, None, "All Libraries");
        for component in online::Component::ALL {
            ui.selectable_value(&mut app.download_filter, Some(component), component.label());
        }
    });
    let releases = app.releases.entries.clone();
    let mut count = 0;
    panel(p).show(ui, |ui| {
        ui.set_min_width((width - 34.0).max(200.0));
        for release in releases.iter().take(8) {
            for component in online::Component::ALL {
                if app
                    .download_filter
                    .is_some_and(|filter| component != filter)
                {
                    continue;
                }
                let cached = online::cached(&app.data, &release.tag, component);
                if !release.contains(component) && cached.is_none() {
                    continue;
                }
                if count > 0 {
                    ui.separator();
                }
                count += 1;
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(format!("{} · SDK {}", component.label(), release.tag))
                                .strong(),
                        );
                        let meta = release.binaries.as_ref().and_then(|binaries| {
                            binaries
                                .iter()
                                .find(|binary| binary.name == component.filename())
                        });
                        let size = meta.map_or_else(String::new, |binary| {
                            format!(" · {:.1} MiB", binary.size as f64 / 1048576.0)
                        });
                        let date = release
                            .published_at
                            .as_ref()
                            .and_then(|date| date.split('T').next())
                            .unwrap_or("");
                        muted(ui, format!("{}{size} · {date}", component.filename()), p);
                        ui.hyperlink_to(
                            "Release notes",
                            format!(
                                "https://github.com/NVIDIA/DLSS/releases/tag/{}",
                                release.tag
                            ),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(path) = cached {
                            let version = path.with_extension("version.txt");
                            let version = std::fs::read_to_string(version).ok();
                            ui.colored_label(
                                p.accent_text(),
                                version.map_or("Cached offline".into(), |version| {
                                    format!("Cached · {version}")
                                }),
                            );
                        } else if ui
                            .add_enabled(
                                !app.busy("download"),
                                egui::Button::new("Download & Cache"),
                            )
                            .clicked()
                        {
                            let data = app.data.clone();
                            let tag = release.tag.clone();
                            app.job("download", move || {
                                let file = online::download(&data, &tag, component)?;
                                let version = platform::file_version(&file)
                                    .unwrap_or_else(|| "file version unavailable".into());
                                Ok(Event::Message(format!(
                                    "{} {version} cached",
                                    component.label()
                                )))
                            });
                        }
                    });
                });
                ui.add_space(5.0);
            }
        }
        if count == 0 {
            muted(
                ui,
                "Check NVIDIA Releases to load the component inventory.",
                p,
            );
        }
    });
    panel(p).show(ui, |ui| {
        ui.label(RichText::new("Community dependencies").size(21.0).strong());
        muted(ui, "Cache individual release archives for offline use. DLSS 5 Studio fetches the packages for supported automatic routes.", p);
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("dependency_package").selected_text(app.dependency.label()).show_ui(ui, |ui| {
                for dep in online::Dependency::ALL {
                    ui.selectable_value(&mut app.dependency, dep, dep.label());
                }
            });
            if ui.add_enabled(!app.busy("dependency_check"), egui::Button::new("Check upstream")).clicked() {
                let package = app.dependency;
                app.job("dependency_check", move || Ok(Event::Dependency(package, online::dependency(package)?)));
            }
            if app.busy("dependency_check") { ui.spinner(); }
        });
        if let Some((_, asset)) = app.dependency_asset.clone().filter(|(package, _)| *package == app.dependency) {
            ui.horizontal_wrapped(|ui| {
                let path = asset.cache_path(&app.data);
                let cached = std::fs::metadata(&path).is_ok_and(|meta| meta.len() == asset.size);
                ui.label(format!("{} · {:.1} MiB", asset.name, asset.size as f64 / 1_048_576.0));
                if ui.add_enabled(!app.busy("dependency_download"), egui::Button::new(if cached { "Verify & download again" } else { "Cache archive" })).clicked() {
                    let data = app.data.clone();
                    app.job("dependency_download", move || {
                        let cached = asset.download(&data)?;
                        Ok(Event::Message(format!("Verified archive cached at {}", cached.display())))
                    });
                }
                if app.busy("dependency_download") { ui.spinner(); }
                if cached { muted(ui, path.display().to_string(), p); }
            });
        }
        ui.horizontal_wrapped(|ui| for &(label, url) in stage::SOURCES { ui.hyperlink_to(label, url); });
    });
}

fn source(ui: &mut Ui, app: &mut App, p: Palette) {
    const FILES: &[(&str, &str)] = &[
        ("main.rs", include_str!("../main.rs")),
        ("layout.rs", include_str!("../layout.rs")),
        ("theme.rs", include_str!("../theme.rs")),
        ("state.rs", include_str!("../state.rs")),
        ("drs.rs", include_str!("../drs.rs")),
        ("stage.rs", include_str!("../stage.rs")),
    ];
    panel(p).show(ui, |ui| {
        ui.label(RichText::new("Rust / eframe source").size(21.0).strong());
        ui.horizontal_wrapped(|ui| {
            for (index, (file, _)) in FILES.iter().enumerate() {
                ui.selectable_value(&mut app.source_index, index, *file);
            }
            if ui.button("Copy source").clicked() {
                ui.ctx().copy_text(FILES[app.source_index].1.into());
            }
        });
        ui.hyperlink_to(
            "Open source repository",
            "https://github.com/ARS-Nova401/ngx-inspector",
        );
        let mut content = FILES[app.source_index].1;
        egui::ScrollArea::both()
            .id_salt("native_source")
            .max_height(450.0)
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut content)
                        .font(egui::TextStyle::Monospace)
                        .code_editor()
                        .desired_width(f32::INFINITY),
                );
            });
    });
}

pub(super) fn monitor(ui: &mut Ui, app: &mut App, p: Palette) {
    let width = ui.available_width();
    ui.horizontal_wrapped(|ui| {
        ui.vertical(|ui| {
            heading(ui, "Real-Time GPU Performance");
            if let Some(sample) = app.gpu() {
                muted(
                    ui,
                    format!("{} · Driver {} · NVIDIA SMI", sample.name, sample.driver),
                    p,
                );
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .button(if app.monitor_paused {
                    "Resume Telemetry"
                } else {
                    "Pause Telemetry"
                })
                .clicked()
            {
                app.monitor_paused = !app.monitor_paused;
            }
            ui.toggle_value(&mut app.prefs.gpu_overlay, "Mini Perf HUD");
            ui.toggle_value(&mut app.prefs.dlss_overlay, "DLSS Indicator");
        });
    });
    ui.separator();
    if app.gpus.is_empty() {
        if let Some(error) = &app.gpu_error {
            ui.colored_label(p.warning, error);
        } else {
            ui.spinner();
            muted(ui, "Reading NVIDIA hardware telemetry…", p);
        }
        return;
    }
    if app.gpus.len() > 1 {
        let names: Vec<_> = app.gpus.iter().map(|gpu| gpu.name.clone()).collect();
        egui::ComboBox::from_id_salt("gpu_monitor_adapter")
            .selected_text(&names[app.gpu_index])
            .show_ui(ui, |ui| {
                for (index, name) in names.iter().enumerate() {
                    ui.selectable_value(&mut app.gpu_index, index, name);
                }
            });
    }
    let sample = app.gpu().unwrap().clone();
    let detected = app
        .installations
        .values()
        .filter(|info| info.stack().is_some())
        .count();
    let managed = app.statuses.values().filter(|&&value| value).count();
    let override_count = app
        .driver_overrides
        .values()
        .filter(|&&value| value)
        .count();
    let stats = [
        (
            "Core & Memory Clock",
            format_metric(sample.core, "MHz"),
            format!("Memory {}", format_metric(sample.memory, "MHz")),
        ),
        (
            "GPU Temperature",
            format_metric(sample.temperature, "°C"),
            "GPU core sensor".into(),
        ),
        (
            "VRAM Usage",
            format!(
                "{} / {}",
                format_metric(sample.vram.map(|v| v / 1024.0), "GiB"),
                format_metric(sample.vram_total.map(|v| v / 1024.0), "GiB")
            ),
            "Dedicated GPU memory".into(),
        ),
        (
            "GPU Load & Power",
            format!(
                "{} · {}",
                format_metric(sample.utilization, "%"),
                format_metric(sample.power, "W")
            ),
            "Current sample".into(),
        ),
        (
            "DLSS Overrides",
            format!("{override_count} driver profiles"),
            format!("{detected} detected neural installs · {managed} managed file sets"),
        ),
    ];
    let cols = if width >= 1050.0 {
        5
    } else if width >= 640.0 {
        3
    } else {
        2
    };
    let card_width = ((width - (cols - 1) as f32 * 12.0) / cols as f32 - 34.0).max(130.0);
    for row in stats.chunks(cols) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            for (title, value, note) in row {
                ui.allocate_ui_with_layout(
                    Vec2::new(card_width + 34.0, 104.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        panel(p).show(ui, |ui| {
                            ui.set_width(card_width);
                            ui.set_min_height(70.0);
                            muted(ui, *title, p);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(value).size(19.0).monospace().strong(),
                                )
                                .truncate(),
                            );
                            ui.add(
                                egui::Label::new(RichText::new(note).small().color(p.muted))
                                    .truncate(),
                            )
                            .on_hover_text(note);
                        });
                    },
                );
            }
        });
    }
    ui.add_space(10.0);
    let Some(history) = app.history.get(&sample.id) else {
        return;
    };
    let series = [
        (
            "Core clock",
            "MHz",
            p.accent_text(),
            history.iter().map(|s| s.core).collect::<Vec<_>>(),
        ),
        (
            "Temperature",
            "°C",
            Color32::from_rgb(248, 157, 86),
            history.iter().map(|s| s.temperature).collect(),
        ),
        (
            "VRAM",
            "GiB",
            Color32::from_rgb(81, 174, 231),
            history.iter().map(|s| s.vram.map(|v| v / 1024.0)).collect(),
        ),
    ];
    panel(p).show(ui, |ui| {
        ui.set_min_width((width - 34.0).max(210.0));
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Hardware Performance Over Time")
                    .size(20.0)
                    .strong(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                for (id, label) in [
                    (3, "VRAM"),
                    (2, "Temperature"),
                    (1, "Clock"),
                    (0, "Combined Overlay"),
                ] {
                    ui.selectable_value(&mut app.monitor_mode, id, label);
                }
            });
        });
        muted(
            ui,
            format!(
                "{} samples · 2-second sampling{}",
                history.len(),
                if app.monitor_mode == 0 {
                    " · Independent scales"
                } else {
                    ""
                }
            ),
            p,
        );
        let (rect, hit) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 238.0), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 7, p.field);
        let bounds = rect.shrink(16.0);
        for n in 0..=5 {
            let y = bounds.top() + bounds.height() * n as f32 / 5.0;
            painter.line_segment(
                [egui::pos2(bounds.left(), y), egui::pos2(bounds.right(), y)],
                Stroke::new(1.0_f32, p.stroke),
            );
        }
        let visible = |index: usize| app.monitor_mode == 0 || app.monitor_mode == index + 1;
        let mut tooltip = Vec::new();
        let pointer = hit.hover_pos().map(|position| {
            (((position.x - bounds.left()) / bounds.width()).clamp(0.0, 1.0)
                * (history.len().saturating_sub(1)) as f32)
                .round() as usize
        });
        for (index, (label, units, color, values)) in series.iter().enumerate() {
            if !visible(index) {
                continue;
            }
            let min = values
                .iter()
                .flatten()
                .copied()
                .reduce(f32::min)
                .unwrap_or(0.0);
            let max = values
                .iter()
                .flatten()
                .copied()
                .reduce(f32::max)
                .unwrap_or(1.0);
            let pad = ((max - min) * 0.13).max(if index == 0 { 25.0 } else { 0.5 });
            let point = |index: usize, value: f32| {
                egui::pos2(
                    bounds.left()
                        + bounds.width() * index as f32
                            / values.len().saturating_sub(1).max(1) as f32,
                    bounds.bottom()
                        - bounds.height() * (value - min + pad) / (max - min + 2.0 * pad),
                )
            };
            for (i, pair) in values.windows(2).enumerate() {
                if let [Some(a), Some(b)] = pair {
                    painter.line_segment(
                        [point(i, *a), point(i + 1, *b)],
                        Stroke::new(2.0_f32, *color),
                    );
                }
            }
            if let Some((i, value)) =
                pointer.and_then(|i| values.get(i).copied().flatten().map(|value| (i, value)))
            {
                painter.circle_filled(point(i, value), 4.0, *color);
                tooltip.push(format!("{label}: {}", format_metric(Some(value), units)));
            }
        }
        if !tooltip.is_empty() {
            hit.on_hover_text(tooltip.join("\n"));
        }
        ui.horizontal_wrapped(|ui| {
            for (index, (name, unit, color, values)) in series.iter().enumerate() {
                if visible(index) {
                    ui.colored_label(
                        *color,
                        format!(
                            "● {name} · {}",
                            format_metric(values.last().copied().flatten(), unit)
                        ),
                    );
                }
            }
        });
    });
    let mini_width = ui.available_width();
    ui.columns(2, |columns| {
        for (ui, title, data, color) in [(
            &mut columns[0],
            "Temperature Trend",
            &series[1].3,
            series[1].2,
        )] {
            panel(p).show(ui, |ui| {
                ui.set_min_width((mini_width / 2.0 - 43.0).max(150.0));
                ui.label(RichText::new(title).strong());
                chart(ui, data.iter().copied(), color, p);
            });
        }
        panel(p).show(&mut columns[1], |ui| {
            ui.set_min_width((mini_width / 2.0 - 43.0).max(150.0));
            ui.label(RichText::new("VRAM Allocation Trend").strong());
            chart(ui, series[2].3.iter().copied(), series[2].2, p);
        });
    });
}

fn format_metric(value: Option<f32>, units: &str) -> String {
    value.map_or_else(
        || "Unavailable".into(),
        |value| {
            if matches!(units, "GiB" | "°C" | "W") {
                format!("{value:.1} {units}")
            } else {
                format!("{value:.0} {units}")
            }
        },
    )
}

fn chart(ui: &mut Ui, values: impl Iterator<Item = Option<f32>>, color: Color32, p: Palette) {
    let values: Vec<_> = values.collect();
    let (rect, hit) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 128.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 5, p.field);
    let bounds = rect.shrink(10.0);
    for step in 0..=4 {
        let y = bounds.top() + bounds.height() * step as f32 / 4.0;
        painter.line_segment(
            [egui::pos2(bounds.left(), y), egui::pos2(bounds.right(), y)],
            Stroke::new(1.0_f32, p.stroke),
        );
    }
    let min = values
        .iter()
        .flatten()
        .copied()
        .reduce(f32::min)
        .unwrap_or(0.0);
    let max = values
        .iter()
        .flatten()
        .copied()
        .reduce(f32::max)
        .unwrap_or(0.0);
    let range = (max - min).max(1.0);
    let n = values.len().max(2) - 1;
    let point = |index: usize, value: f32| {
        egui::pos2(
            bounds.left() + bounds.width() * index as f32 / n as f32,
            bounds.bottom() - bounds.height() * (value - min) / range,
        )
    };
    for (index, pair) in values.windows(2).enumerate() {
        if let [Some(a), Some(b)] = pair {
            painter.line_segment(
                [point(index, *a), point(index + 1, *b)],
                Stroke::new(2.0_f32, color),
            );
        }
    }
    if let Some(pointer) = hit.hover_pos() {
        let index = (((pointer.x - bounds.left()) / bounds.width()).clamp(0.0, 1.0) * n as f32)
            .round() as usize;
        if let Some(Some(value)) = values.get(index) {
            painter.circle_filled(point(index, *value), 4.0, color);
            hit.on_hover_text(format!("{value:.2}"));
        }
    }
}

pub(super) fn overlays(ctx: &egui::Context, app: &mut App, p: Palette) {
    if !app.prefs.gpu_overlay && !app.prefs.dlss_overlay {
        return;
    }
    egui::Area::new(egui::Id::new("overlays"))
        .anchor(
            Align2::RIGHT_BOTTOM,
            egui::vec2(-20.0, if app.notice.is_some() { -54.0 } else { -18.0 }),
        )
        .show(ctx, |ui| {
            ui.set_max_width(315.0);
            if app.prefs.gpu_overlay {
                panel(p).show(ui, |ui| {
                    ui.label(
                        RichText::new("GPU Telemetry")
                            .color(p.accent_text())
                            .strong(),
                    );
                    if let Some(s) = app.gpu() {
                        muted(
                            ui,
                            format!(
                                "{}   ·   {}   ·   {}",
                                format_metric(s.core, "MHz"),
                                format_metric(s.temperature, "°C"),
                                format_metric(s.vram.map(|v| v / 1024.0), "GiB")
                            ),
                            p,
                        );
                    } else {
                        muted(ui, "GPU metrics unavailable", p);
                    }
                });
            }
            if app.prefs.dlss_overlay {
                panel(p).show(ui, |ui| {
                    let stage_count = app.statuses.values().filter(|&&value| value).count();
                    let driver_count = app
                        .driver_overrides
                        .values()
                        .filter(|&&value| value)
                        .count();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("DLSS Overrides").strong());
                        if ui
                            .small_button("×")
                            .on_hover_text("Hide DLSS overlay")
                            .clicked()
                        {
                            app.prefs.dlss_overlay = false;
                        }
                    });
                    muted(
                        ui,
                        if stage_count + driver_count == 0 {
                            "No override verified this session".into()
                        } else {
                            format!(
                                "{stage_count} managed file sets · {driver_count} driver profiles"
                            )
                        },
                        p,
                    );
                });
            }
        });
}

pub(super) fn onboarding(ctx: &egui::Context, app: &mut App, p: Palette) {
    egui::Modal::new(egui::Id::new("welcome"))
        .frame(panel(p).inner_margin(egui::Margin::same(22)))
        .show(ctx, |ui| {
        let width = 720.0_f32.min(ctx.screen_rect().width() - 55.0).max(250.0);
        ui.set_width(width);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                muted(ui, format!("First-Start Setup · Step {} of 3", app.onboarding), p);
                heading(ui, match app.onboarding { 1 => "Welcome to ngx-inspector", 2 => "Quick Settings", _ => "Verify Your Setup" });
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Skip Walkthrough").clicked() { finish(app); }
            });
        });
        ui.separator();
        match app.onboarding {
            1 => {
                let features = [
                    ("Per-Executable Driver Profiles", "Scan installed games and edit their NVIDIA settings. Import or export local .nip files."),
                    ("DLSS 5 Studio", "Detect existing installs and download the components for your game's renderer."),
                    ("NVIDIA DLSS Downloads", "Check for new Super Resolution, Frame Generation and Ray Reconstruction releases."),
                    ("Live GPU Monitor", "View GPU clock speeds, temperature, memory and DLSS configuration."),
                ];
                if width > 540.0 {
                    for row in features.chunks(2) {
                        ui.columns(2, |columns| for (col, (title, text)) in columns.iter_mut().zip(row) {
                            feature_card(col, title, text, p);
                        });
                    }
                } else {
                    for (title, text) in features { feature_card(ui, title, text, p); }
                }
            }
            2 => {
                if width > 540.0 {
                    ui.columns(2, |columns| {
                        panel(p).show(&mut columns[0], |ui| appearance(ui, app, p));
                        panel(p).show(&mut columns[1], |ui| gpu_prefs(ui, app, p));
                    });
                } else {
                    panel(p).show(ui, |ui| appearance(ui, app, p));
                    panel(p).show(ui, |ui| gpu_prefs(ui, app, p));
                }
                ui.checkbox(&mut app.prefs.advanced, "Advanced inspector");
                ui.checkbox(&mut app.prefs.gpu_overlay, "Show Mini Perf HUD");
                ui.checkbox(&mut app.prefs.dlss_overlay, "Show DLSS indicator");
            }
            3 => {
                let gpu = app.gpu().map_or_else(|| "Waiting for NVIDIA GPU telemetry".into(), |sample| format!("{} · Driver {}", sample.name, sample.driver));
                feature_card(ui, "NVIDIA Hardware", &gpu, p);
                ui.checkbox(&mut app.prefs.scan_at_launch, "Scan for installed games");
                ui.checkbox(&mut app.prefs.weekly, "Check NVIDIA releases weekly");
            }
            _ => {}
        }
        ui.separator();
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if app.onboarding > 0 && action(ui, if app.onboarding == 3 { "Start" } else { "Continue →" }, p).clicked() {
                if app.onboarding == 3 { finish(app); } else { app.onboarding += 1; }
            }
            if app.onboarding > 1 && ui.button("Back").clicked() { app.onboarding -= 1; }
        });
    });
}

fn feature_card(ui: &mut Ui, title: &str, description: &str, p: Palette) {
    let width = ui.available_width();
    egui::Frame::new()
        .fill(p.field)
        .corner_radius(10)
        .stroke(Stroke::new(1.0_f32, p.stroke))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_width((width - 30.0).max(150.0));
            ui.set_min_height(67.0);
            ui.label(RichText::new(title).color(p.text).strong());
            muted(ui, description, p);
        });
}

fn finish(app: &mut App) {
    app.prefs.onboarded = true;
    app.onboarding = 0;
    if app.prefs.scan_at_launch {
        app.scan_auto();
    }
}
