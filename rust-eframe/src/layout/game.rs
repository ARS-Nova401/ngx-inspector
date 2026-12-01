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
        ui.label(RichText::new(title).size(20.0).strong());
        let search = app.driver_search.to_lowercase();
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
            ui.push_id(setting.id, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add_sized([215.0, 29.0], egui::Label::new(setting.title));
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
                            .width(176.0)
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

fn file_confirmation(ui: &mut Ui, app: &mut App, game: &Game, p: Palette) {
    if app.online_blocked() {
        ui.colored_label(
            p.warning,
            "Game file changes are blocked for multiplayer and anti-cheat titles.",
        );
        return;
    }
    if game.risk == Risk::Unknown {
        ui.colored_label(p.warning, "Gameplay classification is unverified. Confirm this installation is offline single-player.");
    } else {
        muted(ui, &game.risk_source, p);
    }
    ui.checkbox(
        &mut app.confirm.offline,
        "This installation is for offline single-player only",
    );
    ui.checkbox(
        &mut app.confirm.risk_ack,
        "I reviewed the package and understand the compatibility and anti-cheat risks",
    );
    ui.add(
        egui::TextEdit::singleline(&mut app.confirm.phrase).hint_text("Type OFFLINE to confirm"),
    );
}

pub(super) fn neural(ui: &mut Ui, app: &mut App, game: &Game, p: Palette) {
    let width = ui.available_width();
    let disk = app.installation().cloned();
    let api = app.effective_api(game);
    let recommended = disk.as_ref().and_then(|disk| disk.recommend(game.api));
    let working = ["files", "installation", "swap", "install", "restore"]
        .iter()
        .any(|name| app.busy(name));

    panel(p).show(ui, |ui| {
        ui.set_min_width((width - 34.0).max(200.0));
        ui.horizontal(|ui| {
            let managed = app.stage_status.as_ref().and_then(|status| status.mod_method.as_deref());
            let headline = match (managed, disk.as_ref().and_then(|info| info.stack())) {
                (Some(method), _) => format!("Managed Neural Rendering · {method}"),
                (None, Some(method)) => format!("Existing Neural Rendering · {method}"),
                _ if working => "Inspecting the game installation…".to_owned(),
                _ => "Game installation".to_owned(),
            };
            ui.label(RichText::new(headline).size(20.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let can_restore = app.stage_status.as_ref().is_some_and(|s| s.mod_method.is_some() || !s.components.is_empty());
                if ui.add_enabled(!working && can_restore, egui::Button::new("Restore original files")).clicked() {
                    let data = app.data.clone();
                    let game = game.clone();
                    app.job("restore", move || Ok(Event::Stage(game.id(), stage::restore(&data, &game)?)));
                }
                if ui.add_enabled(!working, egui::Button::new("Rescan game files")).clicked() { app.inspect_files(); }
            });
        });
        if let Some(status) = &app.stage_status {
            if status.altered { ui.colored_label(p.warning, "Managed files have changed since installation. Review recovery before applying again."); }
            for item in &status.components { muted(ui, item, p); }
        }
        if let Some(disk) = &disk {
            let external = disk.external_backup || (disk.stack().is_some() && app.stage_status.as_ref().is_none_or(|status| status.mod_method.is_none()));
            if external { ui.colored_label(p.accent_text(), "Third-party installation detected. Its backup and restore remain with the original tool."); }
            if disk.binaries.is_empty() { muted(ui, "No DLSS components found in the accessible game files.", p); }
            else {
                egui::CollapsingHeader::new(format!("Files on disk · {}", disk.binaries.len()))
                    .default_open(true).show(ui, |ui| {
                        for binary in disk.binaries.iter().take(6) { binary_row(ui, game, binary, p); }
                        if disk.binaries.len() > 6 {
                            egui::CollapsingHeader::new("More files").show(ui, |ui| {
                                for binary in disk.binaries.iter().skip(6) { binary_row(ui, game, binary, p); }
                            });
                        }
                    });
            }
            if !disk.complete { muted(ui, "Inspection reached its file limit or encountered an unreadable folder.", p); }
        }
    });
    ui.add_space(8.0);

    if game.risk == Risk::Online {
        egui::Frame::new()
            .fill(p.warning.gamma_multiply(0.10))
            .stroke(Stroke::new(1.0_f32, p.warning.gamma_multiply(0.65)))
            .corner_radius(12)
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.set_min_width((width - 34.0).max(200.0));
                ui.colored_label(
                    p.warning,
                    RichText::new("Game file changes blocked").strong(),
                );
                muted(ui, &game.risk_source, p);
            });
    }
    panel(p).show(ui, |ui| {
        ui.set_min_width((width - 34.0).max(200.0));
        ui.label(RichText::new(recommended.map_or("Graphics route", stage::Method::label)).size(19.0).strong());
        if let Some(disk) = &disk {
            let evidence = if game.api == Api::Unknown { disk.api_evidence } else { "User-selected API" };
            muted(ui, format!("{} · {} · {evidence}", api.label(), disk.architecture()), p);
        }
        if let Some(recommended) = recommended {
            muted(ui, recommended.detail(), p);
            if recommended == stage::Method::DgVoodoo {
                ui.hyperlink_to("Open the DirectX 9 setup and package requirements", "https://github.com/jlrouzies-fr/DLSS5-Feeder#install-for-a-directx-9-game-beta");
            }
        } else if disk.is_some() {
            muted(ui, "Select the graphics API in Artwork & Details to get a recommendation.", p);
        }
        if let Some(gpu) = app.gpu() {
            muted(ui, format!("{} · Community neural packages require RTX 50 Series in this app", gpu.name), p);
        }
    });

    if !app.online_blocked() {
        egui::CollapsingHeader::new("Authorize offline game file changes")
            .default_open(false)
            .show(ui, |ui| file_confirmation(ui, app, game, p));
    }
    let authorized = !working && !app.online_blocked() && app.confirm.ready() && app.exe.is_some();
    if width > 1020.0 {
        ui.columns(2, |columns| {
            official_dlls(
                &mut columns[0],
                app,
                game,
                p,
                disk.as_ref(),
                authorized,
                working,
            );
            neural_package(&mut columns[1], app, game, p, api, authorized);
        });
    } else {
        official_dlls(ui, app, game, p, disk.as_ref(), authorized, working);
        neural_package(ui, app, game, p, api, authorized);
    }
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
                !working && !app.busy("dll_target") && !app.online_blocked(),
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
                        let data = app.data.clone();
                        let game = game.clone();
                        let exe = app.exe.clone().unwrap();
                        let destination = destination.unwrap();
                        let tag = app.tag.clone();
                        let confirmed = app.confirm.ready();
                        app.job("swap", move || {
                            if !cached {
                                online::download(&data, &tag, kind)?;
                            }
                            Ok(Event::Stage(
                                game.id(),
                                stage::swap(
                                    &data,
                                    &game,
                                    &exe,
                                    &destination,
                                    &tag,
                                    kind,
                                    confirmed,
                                )?,
                            ))
                        });
                    }
                },
            );
        });
    });
}

fn neural_package(ui: &mut Ui, app: &mut App, game: &Game, p: Palette, api: Api, authorized: bool) {
    let width = ui.available_width();
    panel(p).show(ui, |ui| {
        ui.set_min_width((width - 34.0).max(210.0));
        ui.label(
            RichText::new("Community Neural Rendering")
                .size(18.0)
                .strong(),
        );
        let previous = app.method;
        egui::ComboBox::from_id_salt("method")
            .selected_text(app.method.label())
            .show_ui(ui, |ui| {
                for method in stage::Method::ALL
                    .into_iter()
                    .filter(|method| api == Api::Unknown || method.accepts(api))
                {
                    ui.selectable_value(&mut app.method, method, method.label());
                }
            });
        if previous != app.method {
            app.payload = None;
        }
        muted(ui, app.method.detail(), p);
        ui.hyperlink_to(
            "Package setup guide",
            "https://github.com/jlrouzies-fr/DLSS5-Feeder#readme",
        );
        if ui
            .add_enabled(
                !app.busy("payload")
                    && app.exe.is_some()
                    && app.method.accepts(api)
                    && !app.online_blocked(),
                egui::Button::new("Choose unpacked payload…"),
            )
            .clicked()
        {
            let exe = app.exe.clone().unwrap();
            let method = app.method;
            app.job("payload", move || {
                let Some(path) = platform::pick(platform::Picker::Folder)? else {
                    return Ok(Event::Cancelled);
                };
                let payload = stage::prepare(&path, &exe, method)?;
                Ok(Event::PickedPayload(exe, method, payload))
            });
        }
        if app.busy("payload") {
            ui.spinner();
        }
        if let Some(payload) = &app.payload {
            egui::CollapsingHeader::new(format!("{} proposed files", payload.names.len())).show(
                ui,
                |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("payload_preview")
                        .max_height(150.0)
                        .show(ui, |ui| {
                            for path in &payload.names {
                                ui.monospace(path);
                            }
                        });
                },
            );
        }
        let rtx50 = app.rtx50();
        ui.add_enabled_ui(
            authorized && rtx50 && app.method.accepts(api) && app.payload.is_some(),
            |ui| {
                if action(ui, "Install reviewed package", p).clicked() {
                    let payload = app.payload.take().unwrap();
                    let data = app.data.clone();
                    let mut game = game.clone();
                    game.api = api;
                    let exe = app.exe.clone().unwrap();
                    let method = app.method;
                    let confirmed = app.confirm.ready();
                    app.job("install", move || {
                        Ok(Event::Stage(
                            game.id(),
                            stage::install(&data, &game, &exe, method, payload, rtx50, confirmed)?,
                        ))
                    });
                }
            },
        );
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
