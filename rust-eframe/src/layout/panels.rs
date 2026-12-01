use super::game::release_picker;
use super::*;

pub(super) fn presets(ui: &mut Ui, app: &mut App, p: Palette) {
    heading(ui, "Online Presets");
    muted(ui, "Sync .nip files from an HTTPS source, then review the settings against a local executable.", p);
    panel(p).show(ui, |ui| {
        ui.set_min_width((ui.available_width() - 34.0).max(200.0));
        ui.label(RichText::new("Preset catalog").size(21.0).strong());
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut app.prefs.preset_index).desired_width(470.0).hint_text("HTTPS catalog URL"));
            if ui.add_enabled(!app.busy("catalog") && !app.prefs.preset_index.is_empty(), egui::Button::new("Sync catalog")).clicked() {
                let url = app.prefs.preset_index.trim().to_owned();
                app.job("catalog", move || Ok(Event::Presets(online::presets(&url)?)));
            }
        });
        muted(ui, r#"Catalog format: [{"title":"Preset","url":"https://…/preset.nip","description":"Optional"}]"#, p);
        ui.hyperlink_to("NVIDIA Profile Inspector project", "https://github.com/Orbmu2k/nvidiaProfileInspector");
        if app.busy("catalog") { ui.spinner(); }
        if !app.presets.is_empty() {
            ui.add(egui::TextEdit::singleline(&mut app.preset_filter).hint_text("Search synced presets"));
            let filter = app.preset_filter.to_ascii_lowercase();
            let matches: Vec<_> = app.presets.iter().filter(|entry| {
                entry.title.to_ascii_lowercase().contains(&filter) || entry.description.to_ascii_lowercase().contains(&filter)
            }).cloned().collect();
            for entry in matches.into_iter().take(100) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(entry.title).strong());
                    muted(ui, entry.description, p);
                    if ui.add_enabled(!app.busy("preset"), egui::Button::new("Sync & review")).clicked() { app.use_preset(entry.url); }
                });
            }
        }
    });
    panel(p).show(ui, |ui| {
        ui.label(RichText::new("Import a preset").size(21.0).strong());
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut app.preset_url)
                    .desired_width(470.0)
                    .hint_text("HTTPS URL to a .nip file"),
            );
            if ui
                .add_enabled(
                    !app.busy("preset") && !app.preset_url.trim().is_empty(),
                    egui::Button::new("Download & review"),
                )
                .clicked()
            {
                app.use_preset(app.preset_url.trim().to_owned());
            }
            if ui
                .add_enabled(!app.busy("preset"), egui::Button::new("Open a local .nip…"))
                .clicked()
            {
                app.job("preset", || {
                    let Some(path) = platform::pick(platform::Picker::Nip)? else {
                        return Ok(Event::Cancelled);
                    };
                    Ok(Event::Imported(nip::read(&path)?))
                });
            }
            if app.busy("preset") {
                ui.spinner();
            }
        });
    });
}

pub(super) fn settings(ui: &mut Ui, app: &mut App, p: Palette) {
    heading(ui, "Settings");
    ui.horizontal_wrapped(|ui| {
        for (section, title) in [
            (Section::Appearance, "Appearance & DPI"),
            (Section::Downloads, "DLSS Downloads"),
            (Section::Library, "Library & GPU"),
            (Section::Overlays, "Overlays"),
            (Section::Source, "Rust / eframe source"),
        ] {
            ui.selectable_value(&mut app.section, section, title);
        }
    });
    ui.separator();
    match app.section {
        Section::Appearance => {
            panel(p).show(ui, |ui| appearance(ui, app, p));
        }
        Section::Downloads => downloads(ui, app, p),
        Section::Library => {
            panel(p).show(ui, |ui| {
                ui.label(RichText::new("Library").size(21.0).strong());
                ui.checkbox(
                    &mut app.prefs.scan_at_launch,
                    "Scan installed games when the app opens",
                );
                ui.checkbox(&mut app.prefs.advanced, "Advanced inspector by default");
                if ui
                    .add_enabled(!app.busy("scan"), egui::Button::new("Add scan directory…"))
                    .clicked()
                {
                    app.scan_dir();
                }
                let mut remove = None;
                for (index, folder) in app.folders.iter().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(folder.display().to_string());
                        if ui.small_button("Remove from scanning").clicked() {
                            remove = Some(index);
                        }
                    });
                }
                if let Some(index) = remove {
                    app.folders.remove(index);
                    app.dirty = true;
                }
            });
            panel(p).show(ui, |ui| gpu_prefs(ui, app, p));
        }
        Section::Overlays => {
            panel(p).show(ui, |ui| {
                ui.label(RichText::new("In-app overlays").size(21.0).strong());
                ui.checkbox(&mut app.prefs.gpu_overlay, "Show live NVIDIA GPU metrics");
                ui.checkbox(&mut app.prefs.dlss_overlay, "Show verified DLSS override status");
                muted(ui, "Override status reflects driver readback and managed game files. Check the game to confirm rendering.", p);
            });
        }
        Section::Source => source(ui, app, p),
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
    if ui.button("Replay onboarding").clicked() {
        app.onboarding = 1;
    }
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
    ui.checkbox(&mut app.prefs.aero, "Windows Aero backdrop");
    if app.prefs.aero && !app.backdrop_available {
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
    panel(p).show(ui, |ui| {
        ui.set_min_width((ui.available_width() - 34.0).max(200.0));
        ui.label(RichText::new("NVIDIA DLSS Downloads").size(21.0).strong());
        muted(ui, "Cache signed Super Resolution, Ray Reconstruction and Frame Generation DLLs from an NVIDIA SDK release.", p);
        ui.checkbox(&mut app.prefs.weekly, "Check NVIDIA releases once a week while ngx-inspector runs");
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(!app.busy("releases"), egui::Button::new("Check for updates")).clicked() { app.refresh(); }
            if app.busy("releases") { ui.spinner(); }
            if let Some(latest) = app.releases.entries.first() {
                muted(ui, format!("Latest cached release list · {}", latest.tag), p);
                if ui.small_button("Select latest").clicked() { app.tag = latest.tag.clone(); }
            }
        });
        release_picker(ui, app);
        let cached = online::cached(&app.data, &app.tag, app.component);
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(!app.tag.is_empty() && !app.busy("download"), |ui| {
                if action(ui, if cached.is_some() { "Download again" } else { "Cache selected DLL" }, p).clicked() {
                    let data = app.data.clone();
                    let tag = app.tag.clone();
                    let component = app.component;
                    app.job("download", move || {
                        let file = online::download(&data, &tag, component)?;
                        Ok(Event::Message(format!("{tag} · {} cached at {}", component.label(), file.display())))
                    });
                }
            });
            if app.busy("download") { ui.spinner(); }
            if cached.is_some() { muted(ui, "Available offline", p); }
        });
        ui.hyperlink_to("Official NVIDIA releases", "https://github.com/NVIDIA/DLSS/releases");
        if app.selected.is_some() && ui.button("Return to DLSS 5 Studio").clicked() { app.page = Page::Library; }
        if !app.releases.entries.is_empty() {
            ui.separator();
            ui.label(RichText::new("Cache inventory").size(18.0).strong());
            for release in &app.releases.entries {
                let cached: Vec<_> = online::Component::ALL.into_iter()
                    .filter(|&component| online::cached(&app.data, &release.tag, component).is_some())
                    .map(online::Component::label).collect();
                if !cached.is_empty() { muted(ui, format!("{} · {}", release.tag, cached.join(" / ")), p); }
            }
        }
    });
    panel(p).show(ui, |ui| {
        ui.label(RichText::new("Community dependencies").size(21.0).strong());
        muted(ui, "Cache upstream release archives with a published SHA-256. Assemble the packages for your game before opening them in DLSS 5 Studio.", p);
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
    heading(ui, "GPU Monitor");
    if app.gpus.is_empty() {
        if let Some(error) = &app.gpu_error {
            ui.colored_label(p.warning, error);
        } else {
            ui.spinner();
            muted(ui, "Reading NVIDIA hardware telemetry…", p);
        }
        return;
    }
    let names: Vec<_> = app.gpus.iter().map(|gpu| gpu.name.clone()).collect();
    egui::ComboBox::from_id_salt("gpu_monitor_adapter")
        .selected_text(names[app.gpu_index].clone())
        .show_ui(ui, |ui| {
            for (index, name) in names.iter().enumerate() {
                ui.selectable_value(&mut app.gpu_index, index, name);
            }
        });
    let sample = app.gpu().unwrap();
    muted(
        ui,
        format!("Driver {}  ·  nvidia-smi  ·  2 s sampling", sample.driver),
        p,
    );
    let Some(history) = app.history.get(&sample.id) else {
        return;
    };
    let width = ui.available_width();
    let metrics: [(&str, &str, fn(&gpu::Sample) -> Option<f32>, Color32); 6] = [
        ("Graphics clock", "MHz", |s| s.core, p.accent_text()),
        (
            "Temperature",
            "°C",
            |s| s.temperature,
            Color32::from_rgb(248, 157, 86),
        ),
        (
            "VRAM",
            "GiB",
            |s| s.vram.map(|value| value / 1024.0),
            Color32::from_rgb(82, 178, 229),
        ),
        (
            "Memory clock",
            "MHz",
            |s| s.memory,
            Color32::from_rgb(99, 194, 187),
        ),
        (
            "Utilization",
            "%",
            |s| s.utilization,
            Color32::from_rgb(211, 132, 235),
        ),
        (
            "Power draw",
            "W",
            |s| s.power,
            Color32::from_rgb(241, 212, 109),
        ),
    ];
    let cols = if width >= 980.0 {
        3
    } else if width >= 510.0 {
        2
    } else {
        1
    };
    let card_width = (width - (cols - 1) as f32 * 12.0) / cols as f32 - 34.0;
    for row in metrics.chunks(cols) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            for (title, units, metric, color) in row {
                panel(p).show(ui, |ui| {
                    ui.set_width(card_width);
                    ui.label(RichText::new(*title).strong());
                    ui.label(
                        RichText::new(format_metric(metric(sample), units))
                            .size(24.0)
                            .strong()
                            .color(*color),
                    );
                    if *title == "VRAM" && sample.vram_total.is_some() {
                        muted(
                            ui,
                            format!(
                                "{} total",
                                format_metric(sample.vram_total.map(|value| value / 1024.0), "GiB")
                            ),
                            p,
                        );
                    }
                    chart(ui, history.iter().map(metric), *color, p);
                });
            }
        });
    }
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
    egui::Modal::new(egui::Id::new("welcome")).show(ctx, |ui| {
        ui.set_width(490.0_f32.min(ctx.screen_rect().width() - 55.0).max(250.0));
        match app.onboarding {
            1 => {
                heading(ui, "Welcome to ngx-inspector");
                ui.label("Scan installed games, edit NVIDIA driver profiles and follow live GPU telemetry.");
            }
            2 => appearance(ui, app, p),
            _ => {
                ui.label(RichText::new("Finish setup").size(28.0).strong());
                gpu_prefs(ui, app, p);
                ui.checkbox(&mut app.prefs.advanced, "Advanced inspector");
                ui.checkbox(&mut app.prefs.scan_at_launch, "Scan for installed games");
                ui.checkbox(&mut app.prefs.gpu_overlay, "Show live GPU overlay");
            }
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if app.onboarding > 1 && ui.button("Back").clicked() { app.onboarding -= 1; }
            if ui.button("Skip").clicked() { finish(app); }
            if app.onboarding > 0 && action(ui, if app.onboarding == 3 { "Start" } else { "Continue" }, p).clicked() {
                if app.onboarding == 3 { finish(app); } else { app.onboarding += 1; }
            }
        });
    });
}

fn finish(app: &mut App) {
    app.prefs.onboarded = true;
    app.onboarding = 0;
    if app.prefs.scan_at_launch {
        app.scan_auto();
    }
}
