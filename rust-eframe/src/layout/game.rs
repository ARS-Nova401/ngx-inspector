use super::*;
use std::path::PathBuf;

const SWITCH: &[(&str, u32)] = &[("Off", 0), ("On", 1)];
const QUALITY: &[(&str, u32)] = &[
    ("Performance", 0),
    ("Balanced", 1),
    ("Quality", 2),
    ("Application controlled", 3),
    ("DLAA", 4),
    ("Ultra Performance", 5),
    ("Custom", 6),
];
const SR_PRESETS: &[(&str, u32)] = &[
    ("Application default", 0),
    ("C", 3),
    ("E", 5),
    ("F", 6),
    ("J", 10),
    ("K", 11),
    ("L", 12),
    ("M", 13),
    ("Latest", 0x00ff_ffff),
];
const RR_PRESETS: &[(&str, u32)] = &[
    ("Application default", 0),
    ("D", 4),
    ("E", 5),
    ("Latest", 0x00ff_ffff),
];
const NR_PRESETS: &[(&str, u32)] = &[
    ("Application default", 0),
    ("A", 1),
    ("B", 2),
    ("C", 3),
    ("D", 4),
    ("Latest", 0x00ff_ffff),
];

struct Setting {
    id: u32,
    title: &'static str,
    options: &'static [(&'static str, u32)],
}

const DISPLAY: &[Setting] = &[
    Setting {
        id: drs::VSYNC,
        title: "Vertical sync",
        options: &[
            ("Application controlled", 0x60925292),
            ("Off", 0x08416747),
            ("On", 0x47814940),
        ],
    },
    Setting {
        id: drs::REFRESH,
        title: "Preferred refresh rate",
        options: &[("Application controlled", 0), ("Highest available", 1)],
    },
    Setting {
        id: drs::FPS,
        title: "Frame rate limit (FPS)",
        options: &[],
    },
    Setting {
        id: drs::POWER,
        title: "Power management",
        options: &[
            ("Adaptive", 0),
            ("Prefer maximum performance", 1),
            ("Driver controlled", 2),
            ("Optimal power", 5),
        ],
    },
    Setting {
        id: drs::MOTION,
        title: "NVIDIA Smooth Motion",
        options: SWITCH,
    },
    Setting {
        id: drs::MOTION_APIS,
        title: "Smooth Motion APIs",
        options: &[
            ("None", 0),
            ("DX12", 1),
            ("DX11", 2),
            ("DX11 + DX12", 3),
            ("Vulkan", 4),
            ("DX12 + Vulkan", 5),
            ("DX11 + Vulkan", 6),
            ("All supported APIs", 7),
        ],
    },
];
const FILTERS: &[Setting] = &[
    Setting {
        id: drs::FXAA,
        title: "FXAA",
        options: SWITCH,
    },
    Setting {
        id: drs::AA_MODE,
        title: "Antialiasing mode",
        options: &[
            ("Application controlled", 0),
            ("Override", 1),
            ("Enhance", 2),
        ],
    },
    Setting {
        id: drs::AA_METHOD,
        title: "Antialiasing samples",
        options: &[
            ("None", 0),
            ("2× MSAA", 14),
            ("4× MSAA", 16),
            ("8× MSAA", 37),
        ],
    },
    Setting {
        id: drs::AF_MODE,
        title: "Anisotropic filtering mode",
        options: &[("Application controlled", 0), ("Override", 1)],
    },
    Setting {
        id: drs::AF_LEVEL,
        title: "Anisotropic filtering level",
        options: &[("2×", 2), ("4×", 4), ("8×", 8), ("16×", 16)],
    },
];
const NGX: &[Setting] = &[
    Setting {
        id: drs::SR_OVERRIDE,
        title: "Super Resolution driver override",
        options: SWITCH,
    },
    Setting {
        id: drs::SR_PRESET,
        title: "Super Resolution model",
        options: SR_PRESETS,
    },
    Setting {
        id: drs::SR_MODE,
        title: "Super Resolution quality",
        options: QUALITY,
    },
    Setting {
        id: drs::SR_SCALE,
        title: "Super Resolution custom scale (%)",
        options: &[],
    },
    Setting {
        id: drs::RR_OVERRIDE,
        title: "Ray Reconstruction driver override",
        options: SWITCH,
    },
    Setting {
        id: drs::RR_PRESET,
        title: "Ray Reconstruction model",
        options: RR_PRESETS,
    },
    Setting {
        id: drs::RR_MODE,
        title: "Ray Reconstruction quality",
        options: QUALITY,
    },
    Setting {
        id: drs::RR_SCALE,
        title: "Ray Reconstruction custom scale (%)",
        options: &[],
    },
    Setting {
        id: drs::FG_OVERRIDE,
        title: "Frame Generation driver override",
        options: SWITCH,
    },
    Setting {
        id: drs::FG_MODE,
        title: "Frame Generation mode",
        options: &[
            ("Driver default", 0),
            ("Off", 1),
            ("On", 2),
            ("Auto", 3),
            ("Dynamic", 4),
        ],
    },
    Setting {
        id: drs::MFG,
        title: "Generated frames per rendered frame",
        options: &[
            ("Driver default", 0),
            ("1 (2×)", 1),
            ("2 (3×)", 2),
            ("3 (4×)", 3),
            ("4 (5×)", 4),
            ("5 (6×)", 5),
        ],
    },
];
const NR: &[Setting] = &[
    Setting {
        id: drs::NR_OVERRIDE,
        title: "Neural Rendering driver override",
        options: SWITCH,
    },
    Setting {
        id: drs::NR_PRESET,
        title: "Neural Rendering model preset",
        options: NR_PRESETS,
    },
];

fn setting_group(ui: &mut Ui, app: &mut App, title: &str, settings: &[Setting], p: Palette) {
    panel(p).show(ui, |ui| {
        ui.set_min_width((ui.available_width() - 34.0).max(200.0));
        ui.label(RichText::new(title).size(19.0).strong());
        let search = app.driver_search.to_lowercase();
        let width = ui.available_width();
        for setting in settings {
            if !search.is_empty()
                && !setting.title.to_lowercase().contains(&search)
                && !format!("{:08x}", setting.id).contains(search.trim_start_matches("0x"))
            {
                continue;
            }
            let entry = app
                .driver
                .as_ref()
                .and_then(|snapshot| snapshot.settings.get(&setting.id));
            let changed = app.changes.get(&setting.id);
            let pending = changed.is_some();
            let custom =
                changed.is_some() || entry.is_some_and(|entry| entry.local && !entry.predefined);
            if app.modified_only && !custom {
                continue;
            }
            let source = if changed.is_some() {
                "Pending"
            } else if let Some(entry) = entry {
                if !entry.local {
                    "Inherited"
                } else if entry.predefined {
                    "NVIDIA preset"
                } else {
                    "Custom"
                }
            } else if setting.id == drs::MOTION {
                "Not configured"
            } else {
                "Driver value unavailable"
            };
            let current = changed
                .map(|value| value.as_ref())
                .unwrap_or_else(|| entry.map(|entry| &entry.value));
            let mut selected = current.and_then(|v| {
                if let drs::Value::Dword(value) = v {
                    Some(*value)
                } else {
                    None
                }
            });
            let baseline = selected;
            ui.separator();
            ui.push_id(setting.id, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let label_width = if width >= 820.0 { width - 465.0 } else { 200.0 };
                    let description = match setting.id {
                        drs::MOTION => Some("Driver frame interpolation for compatible games"),
                        drs::SR_SCALE | drs::RR_SCALE => {
                            Some("Custom render scale as a percentage")
                        }
                        _ => None,
                    };
                    ui.allocate_ui_with_layout(
                        Vec2::new(label_width, 44.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(label_width);
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.label(RichText::new(setting.title).strong());
                            if let Some(description) = description {
                                ui.label(RichText::new(description).small().color(p.muted));
                            }
                        },
                    );
                    if setting.options.is_empty() {
                        let scale = matches!(setting.id, drs::SR_SCALE | drs::RR_SCALE);
                        let mut limit = selected.unwrap_or(0);
                        let max = if scale { 100 } else { 1023 };
                        if ui
                            .add(egui::DragValue::new(&mut limit).range(0..=max).speed(1.0))
                            .changed()
                        {
                            selected = Some(if scale && limit != 0 {
                                limit.max(33)
                            } else {
                                limit
                            });
                        }
                        muted(
                            ui,
                            if scale {
                                "33–100% in Custom mode · 0 = off"
                            } else {
                                "0 = off"
                            },
                            p,
                        );
                    } else {
                        let label = selected.map_or_else(
                            || {
                                if pending {
                                    "Restore default".into()
                                } else {
                                    "Choose value".into()
                                }
                            },
                            |value| {
                                setting
                                    .options
                                    .iter()
                                    .find(|(_, option)| *option == value)
                                    .map_or_else(
                                        || format!("{value:#010X}"),
                                        |(label, _)| (*label).into(),
                                    )
                            },
                        );
                        egui::ComboBox::from_id_salt("setting")
                            .width(if width >= 820.0 { 208.0 } else { 176.0 })
                            .selected_text(label)
                            .show_ui(ui, |ui| {
                                for (label, value) in setting.options {
                                    ui.selectable_value(&mut selected, Some(*value), *label);
                                }
                            });
                    }
                    if selected != baseline {
                        if let Some(value) = selected {
                            app.changes
                                .insert(setting.id, Some(drs::Value::Dword(value)));
                        }
                    }
                    if ui
                        .small_button("Reset")
                        .on_hover_text("Restore this setting’s driver default")
                        .clicked()
                    {
                        app.changes.insert(setting.id, None);
                    }
                    muted(ui, source, p);
                    if app.prefs.advanced {
                        ui.monospace(format!("{:#010X}", setting.id));
                    }
                });
            });
        }
    });
}

fn driver_head(ui: &mut Ui, app: &mut App, p: Palette, imports: bool) {
    let busy = app.busy("driver");
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(!busy, egui::Button::new("Reload from driver"))
            .clicked()
        {
            app.load_driver();
        }
        if imports
            && ui
                .add_enabled(!app.busy("preset"), egui::Button::new("Import .nip…"))
                .clicked()
        {
            app.job("preset", || {
                let Some(path) = platform::pick(platform::Picker::Nip)? else {
                    return Ok(Event::Cancelled);
                };
                Ok(Event::Imported(nip::read(&path)?))
            });
        }
        if imports
            && ui
                .add_enabled(
                    app.driver.is_some() && !busy,
                    egui::Button::new("Export .nip…"),
                )
                .clicked()
        {
            let snapshot = app.driver.clone().unwrap();
            let exe = app.exe.clone().unwrap();
            app.job("export", move || {
                let Some(path) = platform::pick(platform::Picker::SaveNip)? else {
                    return Ok(Event::Cancelled);
                };
                let title = snapshot.profile.as_deref().unwrap_or("ngx-inspector");
                nip::write(&path, title, &exe, &snapshot.settings)?;
                Ok(Event::Message(format!("Exported {}", path.display())))
            });
        }
        ui.checkbox(&mut app.prefs.advanced, "Advanced");
    });
    if busy {
        ui.spinner();
    }
    if let Some(snapshot) = &app.driver {
        muted(
            ui,
            snapshot.profile.as_ref().map_or_else(
                || "No executable profile yet. Applying edits creates one.".into(),
                |name| format!("Driver profile · {name}"),
            ),
            p,
        );
        if snapshot.applications > 1 {
            ui.colored_label(
                p.warning,
                format!(
                    "This driver profile is shared by {} executables. Changes affect all of them.",
                    snapshot.applications
                ),
            );
        }
    } else if !busy {
        muted(
            ui,
            "Driver profile unavailable. Reload to reconnect to NVAPI.",
            p,
        );
    }
}

fn driver_save(ui: &mut Ui, app: &mut App, p: Palette) {
    if app.changes.is_empty() {
        return;
    }
    let busy = app.busy("driver");
    let shared = app
        .driver
        .as_ref()
        .is_some_and(|snapshot| snapshot.applications > 1);
    panel(p).show(ui, |ui| {
        ui.label(RichText::new(format!("{} pending driver changes", app.changes.len())).strong());
        if shared {
            ui.checkbox(
                &mut app.driver_confirm,
                "Apply these edits to the shared profile",
            );
        }
        ui.horizontal(|ui| {
            ui.add_enabled_ui(
                !busy && app.driver.is_some() && (!shared || app.driver_confirm),
                |ui| {
                    if action(ui, "Apply driver settings", p).clicked() {
                        app.write_driver();
                    }
                },
            );
            if ui
                .add_enabled(!busy, egui::Button::new("Discard changes"))
                .clicked()
            {
                app.changes.clear();
                app.driver_confirm = false;
            }
        });
    });
}

pub(super) fn inspector(ui: &mut Ui, app: &mut App, _game: &Game, p: Palette) {
    driver_head(ui, app, p, true);
    if app.driver.is_none() {
        return;
    }
    if let Some(info) = app.installation() {
        if matches!(
            app.effective_api(_game),
            Api::Dx11 | Api::Dx12 | Api::Vulkan
        ) {
            muted(
                ui,
                format!(
                    "{} · Smooth Motion is set per executable. Restart the game after applying.",
                    info.api_evidence
                ),
                p,
            );
        }
    }
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.driver_search).hint_text("Find driver settings"),
        );
        ui.checkbox(&mut app.modified_only, "Edited settings only");
    });
    driver_save(ui, app, p);
    ui.add_enabled_ui(!app.busy("driver"), |ui| {
        setting_group(ui, app, "Display & Performance", DISPLAY, p);
        muted(ui, "Choose render resolution in the game. Preferred refresh rate is an NVIDIA driver setting.", p);
        setting_group(ui, app, "Antialiasing & Filtering", FILTERS, p);
        setting_group(ui, app, "DLSS Driver Overrides", NGX, p);
        if app.prefs.advanced { all_settings(ui, app, p); }
    });
}

fn all_settings(ui: &mut Ui, app: &mut App, p: Palette) {
    panel(p).show(ui, |ui| {
        ui.label(RichText::new("Additional driver settings").size(20.0).strong());
        let query = app.driver_search.trim().to_ascii_lowercase();
        let entries = app.driver.as_ref().map(|driver| driver.settings.clone()).unwrap_or_default();
        for (id, value) in entries {
            if drs::COMMON.contains(&id) { continue; }
            if app.modified_only && !app.changes.contains_key(&id) && (!value.local || value.predefined) { continue; }
            let hex = format!("{id:08x}");
            if !query.is_empty() && !hex.contains(query.trim_start_matches("0x")) && !value.name.to_ascii_lowercase().contains(&query) { continue; }
            let name = if value.name.is_empty() { "Unnamed driver setting" } else { &value.name };
            ui.push_id(id, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.monospace(format!("0x{hex}"));
                    ui.label(name);
                    let display = match app.changes.get(&id) {
                        Some(Some(value)) => format!("Pending {}", value.display()),
                        Some(None) => "Restore default".into(),
                        None => value.value.display(),
                    };
                    muted(ui, display, p);
                    if ui.small_button("Reset").clicked() { app.changes.insert(id, None); }
                });
            });
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut app.custom_id).desired_width(135.0).hint_text("Setting ID (0x…)"));
            ui.add(egui::TextEdit::singleline(&mut app.custom_value).desired_width(150.0).hint_text("DWORD value"));
            if ui.button("Queue DWORD edit").clicked() {
                match (nip::dword(&app.custom_id), nip::dword(&app.custom_value)) {
                    (Ok(id), Ok(value)) => app.read_setting(id, drs::Value::Dword(value)),
                    _ => app.message("Enter an unsigned DWORD setting ID and value in decimal or 0x hexadecimal.", true),
                }
            }
        });
    });
}

pub(super) fn confirmation_window(ctx: &egui::Context, app: &mut App, p: Palette) {
    use crate::state::Confirmation;
    let Some(game) = app.game() else {
        app.pending_operation = None;
        return;
    };
    let online = game.risk == Risk::Online || game.anti_cheat().is_some();
    let name = game.title.clone();
    let protection = game.anti_cheat().unwrap_or(if online {
        "Multiplayer"
    } else {
        "Unverified protection"
    });
    let phrase = Confirmation::required(online);
    let modal = egui::Modal::new(egui::Id::new("confirm_game_files"))
        .frame(panel(p).inner_margin(egui::Margin::same(22)))
        .show(ctx, |ui| {
        ui.set_width((ctx.screen_rect().width() - 48.0).clamp(285.0, 620.0));
        ui.label(RichText::new(if online { "Multiplayer override confirmation" } else { "Confirm game file changes" }).size(23.0).strong());
        ui.colored_label(p.warning, format!("{name} · {protection}"));
        muted(ui, "These files change how the game loads its graphics runtime. Multiplayer or anti-cheat may reject them or penalize your account.", p);
        ui.separator();
        ui.checkbox(&mut app.confirm.terms, "I understand the compatibility, account and multiplayer risks.");
        ui.checkbox(&mut app.confirm.closed, "I have closed this game and want to change its files.");
        ui.add_space(4.0);
        ui.label(format!("Type {phrase} to continue"));
        ui.add(egui::TextEdit::singleline(&mut app.confirm.phrase).desired_width(315.0).hint_text(phrase));
        ui.separator();
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_enabled_ui(app.confirm.ready(online), |ui| {
                let button = egui::Button::new(RichText::new("Confirm & Continue").strong().color(Color32::from_rgb(28, 12, 4)))
                    .fill(p.warning).corner_radius(8);
                if ui.add(button).clicked() { app.approve_file_operation(); }
            });
            if ui.button("Keep current files").clicked() { app.pending_operation = None; }
        });
    });
    if modal.should_close() {
        app.pending_operation = None;
    }
}

pub(super) fn neural(ui: &mut Ui, app: &mut App, game: &Game, p: Palette) {
    let width = ui.available_width();
    let disk = app.installation().cloned();
    let working = ["files", "installation", "swap", "install", "restore"]
        .iter()
        .any(|name| app.busy(name));

    panel(p).show(ui, |ui| {
        ui.set_min_width((width - 34.0).max(200.0));
        let managed = app.stage_status.as_ref().and_then(|status| status.mod_method.clone());
        let installed = disk.as_ref().and_then(|info| info.stack());
        let can_restore = app.stage_status.as_ref().is_some_and(|s| s.mod_method.is_some() || !s.components.is_empty());
        ui.horizontal_wrapped(|ui| {
            let headline = match (managed.as_deref(), installed) {
                (Some(method), _) => format!("DLSS 5 installed · {method}"),
                (None, Some(method)) => format!("Existing Neural Rendering · {method}"),
                _ => "Game installation".to_owned(),
            };
            ui.label(RichText::new(headline).size(21.0).strong());
            if ui.available_width() > 350.0 {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| restore_actions(ui, app, game, can_restore, working, p));
            } else {
                restore_actions(ui, app, game, can_restore, working, p);
            }
        });
        if let Some(status) = &app.stage_status {
            if status.altered { ui.colored_label(p.warning, "Managed files changed on disk. Check the recovery state before another install."); }
            for item in &status.components { muted(ui, item, p); }
        }
        if let Some(disk) = &disk {
            let external = disk.external_backup || (installed.is_some() && managed.is_none());
            if external {
                muted(ui, "Third-party installation detected. Restore those files with the tool that installed them.", p);
            }
            if disk.binaries.is_empty() {
                muted(ui, "No DLSS components were found in the accessible game files.", p);
            } else {
                ui.horizontal_wrapped(|ui| {
                    for component in online::Component::ALL {
                        if let Some(version) = disk.dlls(component).find_map(|file| file.version.as_deref()) {
                            ui.label(RichText::new(format!("{}  {version}", component.label())).size(13.0).color(p.muted));
                        }
                    }
                });
                egui::CollapsingHeader::new(format!("Files on disk · {}", disk.binaries.len()))
                    .show(ui, |ui| {
                        for binary in &disk.binaries { binary_row(ui, game, binary, p); }
                    });
            }
            if !disk.complete { muted(ui, "Inspection reached its file limit or encountered an unreadable folder.", p); }
        } else if working {
            muted(ui, "Reading the executable and installed components…", p);
        }
    });
    ui.add_space(10.0);

    if game.risk == Risk::Online || game.anti_cheat().is_some() {
        egui::Frame::new()
            .fill(Palette::mix(p.surface, p.warning, 0.075))
            .stroke(Stroke::new(1.0_f32, Palette::mix(p.stroke, p.warning, 0.40)))
            .corner_radius(14)
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.set_min_width((width - 34.0).max(200.0));
                let label = game.anti_cheat().map_or_else(|| "Multiplayer protection".to_owned(), |protection| format!("Multiplayer · {protection}"));
                ui.colored_label(p.warning, RichText::new(label).size(17.0).strong());
                muted(ui, "Changing game files may trigger anti-cheat or account penalties. The install action opens a per-game confirmation.", p);
                if !game.risk_source.is_empty() { muted(ui, &game.risk_source, p); }
            });
        ui.add_space(10.0);
    }

    let api = rendering_api(ui, app, game, disk.as_ref(), p);
    let can_change_files = !working && app.exe.is_some();
    if width > 1010.0 {
        ui.columns(2, |columns| {
            neural_package(
                &mut columns[0],
                app,
                game,
                p,
                api,
                disk.as_ref(),
                can_change_files,
            );
            official_dlls(
                &mut columns[1],
                app,
                game,
                p,
                disk.as_ref(),
                can_change_files,
                working,
            );
        });
    } else {
        neural_package(ui, app, game, p, api, disk.as_ref(), can_change_files);
        official_dlls(ui, app, game, p, disk.as_ref(), can_change_files, working);
    }
    ui.add_space(8.0);
    egui::CollapsingHeader::new("Neural Rendering driver controls").show(ui, |ui| {
        driver_head(ui, app, p, false);
        if app.driver.is_some() && app.rtx50() {
            ui.add_enabled_ui(!app.busy("driver"), |ui| {
                setting_group(ui, app, "Native DLSS 5", NR, p)
            });
            driver_save(ui, app, p);
        }
    });
}

fn restore_actions(
    ui: &mut Ui,
    app: &mut App,
    game: &Game,
    can_restore: bool,
    working: bool,
    p: Palette,
) {
    let restore = egui::Button::new(RichText::new("Restore Originals").color(p.warning));
    if ui.add_enabled(!working && can_restore, restore).clicked() {
        let data = app.data.clone();
        let game = game.clone();
        app.job("restore", move || {
            Ok(Event::Stage(game.id(), stage::restore(&data, &game)?))
        });
    }
    if ui
        .add_enabled(!working, egui::Button::new("Rescan Game Files"))
        .clicked()
    {
        app.inspect_files();
    }
}

fn rendering_api(
    ui: &mut Ui,
    app: &mut App,
    game: &Game,
    disk: Option<&crate::inspect::Installation>,
    p: Palette,
) -> Api {
    let width = ui.available_width();
    let detected = disk.map_or(Api::Unknown, |info| info.api);
    let mut selected = game.api;
    panel(p).show(ui, |ui| {
        ui.set_min_width((width - 34.0).max(200.0));
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Rendering API").size(17.0).strong());
            let auto = if detected == Api::Unknown {
                "Automatic".to_owned()
            } else {
                format!("Automatic · {}", detected.label())
            };
            egui::ComboBox::from_id_salt("studio_renderer")
                .width(220.0)
                .selected_text(if selected == Api::Unknown {
                    auto.clone()
                } else {
                    selected.label().into()
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut selected, Api::Unknown, auto);
                    for api in Api::ALL.into_iter().filter(|api| *api != Api::Unknown) {
                        ui.selectable_value(&mut selected, api, api.label());
                    }
                });
            if let Some(info) = disk {
                muted(ui, info.architecture(), p);
            }
            if let Some(gpu) = app.gpu() {
                muted(ui, &gpu.name, p);
            }
        });
        if selected == Api::Unknown && detected == Api::Unknown && disk.is_some() {
            muted(ui, "Choose the renderer you use to launch this game.", p);
        }
    });
    if selected != game.api {
        if let Some(game) = app.game_mut() {
            game.api = selected;
        }
        app.method_automatic = true;
        app.payload = None;
        app.dirty = true;
    }
    ui.add_space(8.0);
    if selected == Api::Unknown {
        detected
    } else {
        selected
    }
}

fn binary_row(ui: &mut Ui, game: &Game, binary: &crate::inspect::Binary, p: Palette) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(binary.label).strong());
        if let Some(version) = &binary.version {
            ui.monospace(version);
        }
        let path = binary.path.strip_prefix(&game.root).unwrap_or(&binary.path);
        muted(ui, path.display().to_string(), p);
    });
}

fn official_dlls(
    ui: &mut Ui,
    app: &mut App,
    game: &Game,
    p: Palette,
    disk: Option<&crate::inspect::Installation>,
    authorized: bool,
    working: bool,
) {
    let width = ui.available_width();
    panel(p).show(ui, |ui| {
        ui.set_min_width((width - 34.0).max(210.0));
        ui.label(RichText::new("NVIDIA DLSS Components").size(18.0).strong());
        release_picker(ui, app);
        let id = game.id();
        let kind = app.component;
        let found: Vec<_> = disk.into_iter().flat_map(|disk| disk.dlls(kind)).collect();
        let mut destination = app
            .sdk_target
            .as_ref()
            .filter(|(game, component, _)| game == &id && *component == kind)
            .map(|(_, _, path)| path.clone())
            .or_else(|| {
                if found.len() == 1 {
                    Some(found[0].path.clone())
                } else {
                    None
                }
            });
        if !found.is_empty() {
            let selected = destination.as_ref().map(|path| {
                path.strip_prefix(&game.root)
                    .unwrap_or(path)
                    .display()
                    .to_string()
            });
            egui::ComboBox::from_id_salt("installed_dll")
                .width(300.0)
                .selected_text(selected.unwrap_or_else(|| "Choose the game DLL to replace".into()))
                .show_ui(ui, |ui| {
                    for item in &found {
                        let path = item.path.strip_prefix(&game.root).unwrap_or(&item.path);
                        let version = item.version.as_deref().unwrap_or("version unavailable");
                        if ui
                            .selectable_value(
                                &mut destination,
                                Some(item.path.clone()),
                                format!("{version} · {}", path.display()),
                            )
                            .clicked()
                        {
                            app.sdk_target = Some((id.clone(), kind, item.path.clone()));
                        }
                    }
                });
        } else {
            muted(ui, "No installed DLL for this component was detected.", p);
        }
        if ui
            .add_enabled(
                !working && !app.busy("dll_target"),
                egui::Button::new("Browse for installed DLL…"),
            )
            .clicked()
        {
            app.job("dll_target", move || {
                let Some(path) = platform::pick(platform::Picker::Dll)? else {
                    return Ok(Event::Cancelled);
                };
                Ok(Event::DllTarget(id, kind, path))
            });
        }
        let cached = online::cached(&app.data, &app.tag, kind).is_some();
        let available = cached
            || app
                .releases
                .entries
                .iter()
                .any(|release| release.tag == app.tag && release.contains(kind));
        ui.horizontal_wrapped(|ui| {
            if ui.button("DLSS Downloads").clicked() {
                app.page = Page::Settings;
                app.section = Section::Downloads;
            }
            ui.add_enabled_ui(
                authorized && available && destination.is_some() && !app.busy("download"),
                |ui| {
                    if action(
                        ui,
                        if cached {
                            "Apply cached DLL"
                        } else {
                            "Download & Apply"
                        },
                        p,
                    )
                    .clicked()
                    {
                        app.request_file_operation(crate::state::FileOperation::Sdk {
                            destination: destination.unwrap(),
                            tag: app.tag.clone(),
                            kind,
                        });
                    }
                },
            );
        });
    });
}

fn neural_package(
    ui: &mut Ui,
    app: &mut App,
    game: &Game,
    p: Palette,
    api: Api,
    disk: Option<&crate::inspect::Installation>,
    allowed: bool,
) {
    let width = ui.available_width();
    let recommended = disk.and_then(|info| info.recommend(api));
    if app.method_automatic {
        if let Some(method) = recommended {
            app.method = method;
        }
    }
    let prior = app.method;
    let machine = disk.and_then(|info| info.machine);
    let managed = app
        .stage_status
        .as_ref()
        .is_some_and(|status| status.mod_method.is_some());
    panel(p).show(ui, |ui| {
        ui.set_min_width((width - 34.0).max(210.0));
        ui.label(RichText::new("DLSS 5 Neural Rendering").size(21.0).strong());
        muted(ui, "Installation route", p);
        let selected = if app.method_automatic {
            recommended.map_or_else(|| "Automatic".to_owned(), |method| format!("Automatic · {}", method.label()))
        } else { app.method.label().into() };
        egui::ComboBox::from_id_salt("method")
            .selected_text(selected)
            .width((ui.available_width() - 20.0).clamp(210.0, 440.0))
            .show_ui(ui, |ui| {
                if ui.selectable_label(app.method_automatic, "Automatic (recommended)").clicked() {
                    app.method_automatic = true;
                    if let Some(method) = recommended { app.method = method; }
                }
                for method in stage::Method::ALL.into_iter().filter(|method| api == Api::Unknown || method.accepts(api)) {
                    if ui.selectable_label(!app.method_automatic && app.method == method, method.label()).clicked() {
                        app.method_automatic = false;
                        app.method = method;
                    }
                }
            });
        if prior != app.method { app.payload = None; }
        if api != Api::Unknown { muted(ui, app.method.detail(), p); }
        let automatic = crate::payload::automatic(app.method, api, machine);
        let online_rules = app.method.accepts(api);
        let gpu = app.rtx50();
        if let Some((id, progress)) = &app.install_progress {
            if id == &game.id() { ui.horizontal_wrapped(|ui| { ui.spinner(); muted(ui, progress, p); }); }
        } else if managed {
            muted(ui, "Restore the current managed installation before changing routes.", p);
        } else if automatic {
            muted(ui, "Downloads and caches the upstream components. An install journal tracks changes for recovery.", p);
        } else if api != Api::Unknown {
            muted(ui, "This route uses a prepared local package.", p);
        }
        if !gpu && app.gpu().is_some() { muted(ui, "This neural package requires an RTX 50 Series GPU.", p); }
        ui.add_space(5.0);
        ui.add_enabled_ui(allowed && automatic && gpu && !managed, |ui| {
            if action(ui, "Download & Install DLSS 5", p).clicked() {
                app.request_file_operation(crate::state::FileOperation::Neural { automatic: true });
            }
        });
        egui::CollapsingHeader::new("Manual package").default_open(!automatic && online_rules).show(ui, |ui| {
            ui.hyperlink_to("Upstream setup guide", "https://github.com/jlrouzies-fr/DLSS5-Feeder#readme");
            if ui.add_enabled(allowed && !app.busy("payload") && online_rules, egui::Button::new("Choose unpacked folder…")).clicked() {
                let exe = app.exe.clone().unwrap();
                let method = app.method;
                app.job("payload", move || {
                    let Some(path) = platform::pick(platform::Picker::Folder)? else { return Ok(Event::Cancelled); };
                    Ok(Event::PickedPayload(exe.clone(), method, stage::prepare(&path, &exe, method)?))
                });
            }
            if let Some(payload) = &app.payload {
                egui::CollapsingHeader::new(format!("{} proposed files", payload.names.len())).show(ui, |ui| {
                    egui::ScrollArea::vertical().id_salt("payload_preview").max_height(150.0).show(ui, |ui| {
                        for path in &payload.names { ui.monospace(path); }
                    });
                });
            }
            ui.add_enabled_ui(allowed && gpu && online_rules && app.payload.is_some() && !managed, |ui| {
                if action(ui, "Install Local Package", p).clicked() {
                    app.request_file_operation(crate::state::FileOperation::Neural { automatic: false });
                }
            });
        });
    });
}

pub(super) fn release_picker(ui: &mut Ui, app: &mut App) {
    ui.horizontal_wrapped(|ui| {
        let tag = if app.tag.is_empty() {
            "No cached release list"
        } else {
            &app.tag
        };
        egui::ComboBox::from_id_salt("release_version")
            .selected_text(tag)
            .width(160.0)
            .show_ui(ui, |ui| {
                for release in &app.releases.entries {
                    ui.selectable_value(&mut app.tag, release.tag.clone(), &release.tag);
                }
            });
        egui::ComboBox::from_id_salt("release_component")
            .selected_text(app.component.label())
            .width(150.0)
            .show_ui(ui, |ui| {
                for component in online::Component::ALL {
                    ui.selectable_value(&mut app.component, component, component.label());
                }
            });
    });
}

pub(super) fn game_details(ui: &mut Ui, app: &mut App, game: &Game, p: Palette) {
    panel(p).show(ui, |ui| {
        ui.label(RichText::new("Installation").size(20.0).strong());
        ui.label(game.root.display().to_string());
        if let Some(steam) = game.steam_id {
            ui.hyperlink_to(
                format!("Steam App {steam}"),
                format!("https://store.steampowered.com/app/{steam}/"),
            );
        }
        let mut api = game.api;
        egui::ComboBox::from_label("Graphics API")
            .selected_text(api.label())
            .show_ui(ui, |ui| {
                for option in Api::ALL {
                    ui.selectable_value(&mut api, option, option.label());
                }
            });
        if api != game.api {
            if let Some(game) = app.game_mut() {
                game.api = api;
            }
            app.method = stage::Method::suggested(api);
            app.payload = None;
            app.dirty = true;
        }
        if game.risk != Risk::Online && ui.button("Mark as multiplayer / anti-cheat").clicked() {
            if let Some(game) = app.game_mut() {
                game.risk = Risk::Online;
                game.risk_source = "Manually marked multiplayer".into();
            }
            app.dirty = true;
        }
        if app.exe.as_ref().is_some_and(|exe| !exe.is_file()) {
            ui.colored_label(
                p.warning,
                "The selected executable could not be found at this path.",
            );
        }
    });
    panel(p).show(ui, |ui| {
        ui.label(RichText::new("Artwork & Accent").size(20.0).strong());
        let texture = app.artwork(game);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(270.0, 126.0), egui::Sense::hover());
        paint_cover(ui, rect, texture, game, p, p.accent);
        let mut accent = game.accent.unwrap_or(app.prefs.accent);
        ui.horizontal(|ui| {
            if ui.color_edit_button_srgb(&mut accent).changed() {
                if let Some(game) = app.game_mut() {
                    game.accent = Some(accent);
                }
                app.dirty = true;
            }
            if ui.button("Choose Artwork…").clicked() {
                app.set_art(game);
            }
            if ui
                .add_enabled(game.art.is_some(), egui::Button::new("Use Steam artwork"))
                .clicked()
            {
                if let Some(game) = app.game_mut() {
                    game.art = None;
                }
                app.art.remove(&game.id());
                app.dirty = true;
            }
        });
    });
}

pub(super) fn import_window(ctx: &egui::Context, app: &mut App) {
    let mut open = true;
    egui::Window::new("Review NVIDIA Profile Inspector import")
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(510.0)
        .show(ctx, |ui| {
            if app.imports.is_empty() {
                return;
            }
            let selected = app.import_index.min(app.imports.len() - 1);
            egui::ComboBox::from_label("Imported profile")
                .selected_text(&app.imports[selected].name)
                .show_ui(ui, |ui| {
                    for (id, profile) in app.imports.iter().enumerate() {
                        ui.selectable_value(&mut app.import_index, id, &profile.name);
                    }
                });
            let mut exe = app.exe.clone();
            let label = exe
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "Choose an installation".into());
            let mut target: Option<(String, PathBuf)> = None;
            egui::ComboBox::from_label("Target executable")
                .selected_text(label)
                .show_ui(ui, |ui| {
                    for game in &app.games {
                        for file in &game.executables {
                            let file_label = file.file_name().unwrap_or_default().to_string_lossy();
                            if ui
                                .selectable_value(
                                    &mut exe,
                                    Some(file.clone()),
                                    format!("{} · {file_label}", game.title),
                                )
                                .clicked()
                            {
                                target = Some((game.id(), file.clone()));
                            }
                        }
                    }
                });
            if let Some((id, file)) = target {
                app.open(id, GamePage::Inspector);
                if app.exe.as_ref() != Some(&file) {
                    app.select_exe(file);
                }
            }
            let profile = &app.imports[app.import_index];
            ui.label(format!(
                "{} settings · {}",
                profile.settings.len(),
                profile.executables.join(", ")
            ));
            egui::ScrollArea::vertical()
                .max_height(210.0)
                .show(ui, |ui| {
                    for (id, value) in &profile.settings {
                        ui.monospace(format!(
                            "{id:#010X}   {}",
                            value.as_ref().map_or_else(String::new, drs::Value::display)
                        ));
                    }
                });
            if ui
                .add_enabled(
                    app.exe.is_some() && !app.busy("driver") && !profile.settings.is_empty(),
                    egui::Button::new("Queue profile changes"),
                )
                .clicked()
            {
                let values = profile.settings.clone();
                app.changes.extend(values);
                app.game_page = GamePage::Inspector;
                app.page = Page::Library;
                app.load_driver();
                app.show_import = false;
            }
        });
    if !open {
        app.show_import = false;
    }
}
