use crate::models::{
    GameDlss5Payload, ScanBatchProgressEvent, ScanFolderInput, ScanGamesResult, ScannedGameProfile,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Known non-game Steam AppIDs & Windows helper tools that should never pollute a game library.
const IGNORED_STEAM_APPIDS: &[&str] = &[
    "228980",  // Steamworks Common Redistributables
    "250820",  // SteamVR
    "431960",  // Wallpaper Engine
    "993090",  // Lossless Scaling
    "1812620", // DSX
    "382110",  // Virtual Desktop
    "1070560", // Steam Linux Runtime
    "1391110", // Steam Linux Runtime - Soldier
    "1628350", // Steam Linux Runtime - Sniper
    "1493710", // Proton Experimental
];

const IGNORED_TITLE_KEYWORDS: &[&str] = &[
    "steamworks common",
    "steamvr",
    "proton ",
    "steam linux runtime",
    "redistributable",
    "virtual desktop",
    "wallpaper engine",
    "lossless scaling",
    "dsx",
    "shader precaching",
];

const IGNORED_EXE_SUBSTRINGS: &[&str] = &[
    "unins",
    "crashhandler",
    "crashreport",
    "crashpad",
    "crashdump",
    "crashsender",
    "bugsplat",
    "breakpad",
    "ue4prereq",
    "ueprereq",
    "helper",
    "redist",
    "easyhook",
    "removeusb",
    "createdump",
    "gamelaunchhelper",
    "prereq",
    "vcredist",
    "vc_redist",
    "dxsetup",
    "dotnet",
    "webview",
    "updater",
    "setup",
    "install",
    "directx",
    "vrmonitor",
    "vrserver",
    "vrcompositor",
    "vrdashboard",
    "7z",
    "ffmpeg",
    "python",
    "node.exe",
    "cef",
    "qtwebengine",
    "nvngx",
    "nvbackend",
    "eac_launcher",
    "easyanticheat_setup",
    "beservice",
    "battleye",
    "benchmark_helper",
    "report",
    "telemetry",
    "diagnostics",
    "activate",
    "configtool",
    "register",
    "patcher",
    "bootstrapper",
    "elevate",
    "cleanup",
    "dump",
    "service",
    "svc.exe",
];

/// Popular competitive/anti-cheat Steam AppIDs for immediate multiplayer safety protection.
const KNOWN_MULTIPLAYER_STEAM_APPIDS: &[(&str, &str)] = &[
    ("730", "Valve Anti-Cheat (VAC Live)"),
    ("1245620", "Easy Anti-Cheat (EAC)"),
    ("1172470", "Easy Anti-Cheat (EAC)"),
    ("1085660", "BattlEye Anti-Cheat"),
    ("578080", "BattlEye / Zakynthos"),
    ("252490", "Easy Anti-Cheat (EAC)"),
    ("359550", "BattlEye Anti-Cheat"),
    ("1938090", "RICOCHET Anti-Cheat"),
    ("2073850", "Easy Anti-Cheat (EAC)"),
    ("2767030", "NetEase Anti-Cheat"),
    ("553850", "nProtect GameGuard"),
    ("2357570", "Blizzard Defense Matrix"),
    ("2344520", "Blizzard Warden"),
    ("1599340", "Easy Anti-Cheat (EAC)"),
    ("271590", "BattlEye Anti-Cheat"),
];

pub fn discover_default_scan_folders() -> Vec<ScanFolderInput> {
    let mut folders: Vec<ScanFolderInput> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    let mut push_folder = |id: String, launcher: &str, path: PathBuf, default_enabled: bool| {
        let normalized = normalize_path_str(&path);
        let key = normalized.to_lowercase();
        if normalized.is_empty() || seen.contains(&key) {
            return;
        }
        let exists = path.exists() && path.is_dir();
        seen.insert(key);
        folders.push(ScanFolderInput {
            id,
            launcher: launcher.to_string(),
            path: normalized,
            enabled: default_enabled && exists,
            detected_titles: 0,
            exists_on_disk: Some(exists),
        });
    };

    // 1. Steam root + every library drive parsed from libraryfolders.vdf
    let steam_roots = find_steam_roots();
    let mut steam_idx = 0usize;
    for steam_root in steam_roots {
        let libs = parse_steam_library_folders(&steam_root);
        for lib in libs {
            let common = lib.join("steamapps").join("common");
            steam_idx += 1;
            push_folder(format!("scan_steam_{steam_idx}"), "Steam", common, true);
        }
    }
    if steam_idx == 0 {
        push_folder(
            "scan_steam_default".to_string(),
            "Steam",
            PathBuf::from(r"C:\Program Files (x86)\Steam\steamapps\common"),
            true,
        );
    }

    // 2. Epic Games (manifests auto-scanned + standard directory)
    for (idx, p) in [
        r"C:\Program Files\Epic Games",
        r"D:\Epic Games",
        r"E:\Epic Games",
    ]
    .iter()
    .enumerate()
    {
        let pb = PathBuf::from(p);
        if idx == 0 || pb.exists() {
            push_folder(format!("scan_epic_{idx}"), "Epic Games", pb, true);
        }
    }

    // 3. Xbox / Microsoft Store across drives
    for (idx, p) in [
        r"C:\XboxGames",
        r"D:\XboxGames",
        r"E:\XboxGames",
        r"F:\XboxGames",
    ]
    .iter()
    .enumerate()
    {
        let pb = PathBuf::from(p);
        if idx == 0 || pb.exists() {
            push_folder(format!("scan_xbox_{idx}"), "Xbox", pb, true);
        }
    }

    // 4. Battle.net
    push_folder(
        "scan_battlenet_0".to_string(),
        "Battle.net",
        PathBuf::from(r"C:\Program Files (x86)\Battle.net"),
        true,
    );

    // 5. GOG Galaxy
    for (idx, p) in [
        r"C:\GOG Games",
        r"C:\Program Files (x86)\GOG Galaxy\Games",
        r"D:\GOG Games",
    ]
    .iter()
    .enumerate()
    {
        let pb = PathBuf::from(p);
        if idx == 0 || pb.exists() {
            push_folder(format!("scan_gog_{idx}"), "GOG", pb, true);
        }
    }

    // 6. EA App
    for (idx, p) in [r"C:\Program Files\EA Games", r"D:\EA Games"]
        .iter()
        .enumerate()
    {
        let pb = PathBuf::from(p);
        if idx == 0 || pb.exists() {
            push_folder(format!("scan_ea_{idx}"), "EA App", pb, true);
        }
    }

    // 7. Ubisoft Connect
    for (idx, p) in [
        r"C:\Program Files (x86)\Ubisoft\Ubisoft Game Launcher\games",
        r"D:\Ubisoft Game Launcher\games",
    ]
    .iter()
    .enumerate()
    {
        let pb = PathBuf::from(p);
        if idx == 0 || pb.exists() {
            push_folder(format!("scan_ubisoft_{idx}"), "Ubisoft Connect", pb, true);
        }
    }

    // 8. Rockstar Games
    for (idx, p) in [r"C:\Program Files\Rockstar Games", r"D:\Rockstar Games"]
        .iter()
        .enumerate()
    {
        let pb = PathBuf::from(p);
        if idx == 0 || pb.exists() {
            push_folder(format!("scan_rockstar_{idx}"), "Rockstar Games", pb, true);
        }
    }

    folders
}

pub fn pick_folder_dialog() -> Option<String> {
    rfd::FileDialog::new()
        .set_title("Select Game Installation Directory")
        .pick_folder()
        .map(|p| normalize_path_str(&p))
}

pub fn pick_game_exe_dialog(timestamp: &str) -> Option<ScannedGameProfile> {
    let exe_path = rfd::FileDialog::new()
        .set_title("Select Game Executable (.exe)")
        .add_filter("Windows Executables", &["exe"])
        .pick_file()?;

    build_profile_from_exe(&exe_path, "Custom", None, None, timestamp)
}

/// Extracts a normalized physical drive / network share key so folders on DIFFERENT drives
/// scan concurrently in parallel while folders on the SAME drive (especially HDDs) are strictly
/// serialized on a single worker thread to prevent disk head thrashing.
pub fn extract_drive_key(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('/', "\\");
    let trimmed = raw.trim_start_matches(r"\\?\");
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        return format!("{}:", (bytes[0] as char).to_ascii_uppercase());
    }
    if let Some(unc) = trimmed.strip_prefix(r"\\") {
        let mut parts = unc.split('\\').filter(|s| !s.is_empty());
        if let (Some(server), Some(share)) = (parts.next(), parts.next()) {
            return format!(r"\\{}\{}", server.to_uppercase(), share.to_uppercase());
        }
    }
    let posix = path.to_string_lossy();
    if posix.starts_with('/') {
        let segs: Vec<&str> = posix.split('/').filter(|s| !s.is_empty()).collect();
        if segs.len() >= 2 && matches!(segs[0], "mnt" | "media" | "Volumes") {
            return format!("/{}/{}", segs[0], segs[1].to_lowercase());
        }
    }
    "ROOT".to_string()
}

#[derive(Clone)]
enum DriveScanTask {
    SteamLibrary {
        lib_root: PathBuf,
        matching_folder_ids: Vec<String>,
    },
    ManifestGame {
        launcher: String,
        game_dir: PathBuf,
        title: Option<String>,
        explicit_exe: Option<PathBuf>,
        credit_folder_id: Option<String>,
    },
    Directory {
        folder: ScanFolderInput,
    },
}

pub fn scan_all_games(folders: &[ScanFolderInput], timestamp: &str) -> ScanGamesResult {
    scan_all_games_streaming(folders, timestamp, |_| {})
}

pub fn scan_all_games_streaming<F>(
    folders: &[ScanFolderInput],
    timestamp: &str,
    on_batch: F,
) -> ScanGamesResult
where
    F: Fn(ScanBatchProgressEvent) + Send + Sync,
{
    let enabled_launchers: HashSet<String> = folders
        .iter()
        .filter(|f| f.enabled)
        .map(|f| f.launcher.to_lowercase())
        .collect();

    let disabled_steam_commons: HashSet<String> = folders
        .iter()
        .filter(|f| !f.enabled && f.launcher == "Steam")
        .map(|f| normalize_path_str(Path::new(&f.path)).to_lowercase())
        .collect();

    let mut tasks_by_drive: BTreeMap<String, Vec<DriveScanTask>> = BTreeMap::new();
    let mut covered_steam_commons: HashSet<String> = HashSet::new();
    let mut extra_scanned_sources = 0usize;

    // 1. Plan Steam ACF Manifest Libraries + non-Steam shortcuts.vdf per physical drive
    if enabled_launchers.contains("steam") {
        let mut steam_lib_roots: Vec<PathBuf> = Vec::new();
        let detected_steam_roots = find_steam_roots();
        for root in &detected_steam_roots {
            for lib in parse_steam_library_folders(root) {
                if !steam_lib_roots.contains(&lib) {
                    steam_lib_roots.push(lib);
                }
            }
        }
        for f in folders.iter().filter(|f| f.enabled && f.launcher == "Steam") {
            let p = PathBuf::from(&f.path);
            let leaf = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            let resolved_lib = if leaf == "common" {
                p.parent().and_then(Path::parent).map(Path::to_path_buf)
            } else if leaf == "steamapps" {
                p.parent().map(Path::to_path_buf)
            } else if p.join("steamapps").exists() {
                Some(p.clone())
            } else {
                None
            };
            if let Some(lib_buf) = resolved_lib {
                if !steam_lib_roots.contains(&lib_buf) {
                    steam_lib_roots.push(lib_buf);
                }
            }
        }

        for lib_root in steam_lib_roots {
            let steamapps = lib_root.join("steamapps");
            if !steamapps.exists() {
                continue;
            }
            let common = steamapps.join("common");
            let common_key = normalize_path_str(&common).to_lowercase();
            // Skip explicitly disabled Steam libraries
            if disabled_steam_commons.contains(&common_key) {
                continue;
            }
            covered_steam_commons.insert(common_key.clone());

            let matching_folder_ids: Vec<String> = folders
                .iter()
                .filter(|f| {
                    f.enabled
                        && f.launcher == "Steam"
                        && normalize_path_str(Path::new(&f.path)).to_lowercase() == common_key
                })
                .map(|f| f.id.clone())
                .collect();

            let drive = extract_drive_key(&lib_root);
            tasks_by_drive
                .entry(drive)
                .or_default()
                .push(DriveScanTask::SteamLibrary {
                    lib_root,
                    matching_folder_ids,
                });
        }

        // Parse Steam non-Steam game shortcuts (userdata/*/config/shortcuts.vdf)
        for root in &detected_steam_roots {
            let userdata = root.join("userdata");
            if let Ok(users) = fs::read_dir(&userdata) {
                for user in users.flatten() {
                    let vdf = user.path().join("config").join("shortcuts.vdf");
                    if let Ok(bytes) = fs::read(&vdf) {
                        for sc in parse_steam_shortcuts_vdf(&bytes) {
                            if is_ignored_title(&sc.app_name) {
                                continue;
                            }
                            let exe_pb = PathBuf::from(&sc.exe);
                            let exe_lower = exe_pb
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or("")
                                .to_lowercase();
                            if !exe_lower.ends_with(".exe")
                                || is_ignored_exe(&exe_lower)
                                || !exe_pb.is_file()
                            {
                                continue;
                            }
                            let game_dir = if !sc.start_dir.is_empty() && Path::new(&sc.start_dir).is_dir() {
                                PathBuf::from(&sc.start_dir)
                            } else {
                                exe_pb.parent().unwrap_or(Path::new(".")).to_path_buf()
                            };
                            let drive = extract_drive_key(&game_dir);
                            tasks_by_drive
                                .entry(drive)
                                .or_default()
                                .push(DriveScanTask::ManifestGame {
                                    launcher: "Steam".to_string(),
                                    game_dir,
                                    title: Some(sc.app_name),
                                    explicit_exe: Some(exe_pb),
                                    credit_folder_id: None,
                                });
                        }
                    }
                }
            }
        }
    }

    // 2. Plan Epic Games Manifests -> dispatch each game inspection to the drive where it is actually installed!
    if enabled_launchers.contains("epic games") {
        let manifests_dir = PathBuf::from(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests");
        if manifests_dir.exists() {
            extra_scanned_sources += 1;
            let first_epic_id = folders
                .iter()
                .find(|f| f.enabled && f.launcher == "Epic Games")
                .map(|f| f.id.clone());

            if let Ok(entries) = fs::read_dir(&manifests_dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.extension().and_then(|s| s.to_str()) != Some("item") {
                        continue;
                    }
                    let Ok(raw) = fs::read_to_string(&p) else {
                        continue;
                    };
                    let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) else {
                        continue;
                    };
                    let Some(install_loc) = json.get("InstallLocation").and_then(|v| v.as_str()) else {
                        continue;
                    };
                    let display_name = json
                        .get("DisplayName")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Epic Game")
                        .to_string();
                    if is_ignored_title(&display_name) {
                        continue;
                    }
                    let game_dir = PathBuf::from(install_loc);
                    let launch_exe = json
                        .get("LaunchExecutable")
                        .and_then(|v| v.as_str())
                        .map(|rel| game_dir.join(rel));

                    let drive = extract_drive_key(&game_dir);
                    tasks_by_drive
                        .entry(drive)
                        .or_default()
                        .push(DriveScanTask::ManifestGame {
                            launcher: "Epic Games".to_string(),
                            game_dir,
                            title: Some(display_name),
                            explicit_exe: launch_exe,
                            credit_folder_id: first_epic_id.clone(),
                        });
                }
            }
        }
    }

    // 3. Plan GOG Registry Entries
    #[cfg(windows)]
    if enabled_launchers.contains("gog") {
        use winreg::enums::HKEY_LOCAL_MACHINE;
        use winreg::RegKey;
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        if let Ok(gog_root) = hklm.open_subkey(r"SOFTWARE\WOW6432Node\GOG.com\Games") {
            extra_scanned_sources += 1;
            let first_gog_id = folders
                .iter()
                .find(|f| f.enabled && f.launcher == "GOG")
                .map(|f| f.id.clone());

            for sub_name in gog_root.enum_keys().flatten() {
                if let Ok(sub) = gog_root.open_subkey(&sub_name) {
                    let path_str: String = sub.get_value("path").unwrap_or_default();
                    let exe_str: String = sub.get_value("exe").unwrap_or_default();
                    let title: String = sub.get_value("gameName").unwrap_or_default();
                    if path_str.is_empty() || is_ignored_title(&title) {
                        continue;
                    }
                    let game_dir = PathBuf::from(&path_str);
                    let explicit_exe = if exe_str.is_empty() {
                        None
                    } else {
                        Some(PathBuf::from(&exe_str))
                    };
                    let drive = extract_drive_key(&game_dir);
                    tasks_by_drive
                        .entry(drive)
                        .or_default()
                        .push(DriveScanTask::ManifestGame {
                            launcher: "GOG".to_string(),
                            game_dir,
                            title: if title.is_empty() { None } else { Some(title) },
                            explicit_exe,
                            credit_folder_id: first_gog_id.clone(),
                        });
                }
            }
        }
    }

    // 3b. Plan EA App, Ubisoft Connect & Rockstar Games Registry Entries on Windows
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_LOCAL_MACHINE;
        use winreg::RegKey;
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

        if enabled_launchers.contains("ea app") {
            for reg_path in [r"SOFTWARE\WOW6432Node\EA Games", r"SOFTWARE\EA Games"] {
                if let Ok(ea_root) = hklm.open_subkey(reg_path) {
                    extra_scanned_sources += 1;
                    let first_ea_id = folders
                        .iter()
                        .find(|f| f.enabled && f.launcher == "EA App")
                        .map(|f| f.id.clone());
                    for sub_name in ea_root.enum_keys().flatten() {
                        if let Ok(sub) = ea_root.open_subkey(&sub_name) {
                            let dir_str: String = sub.get_value("Install Dir").unwrap_or_default();
                            if dir_str.is_empty() || is_ignored_title(&sub_name) {
                                continue;
                            }
                            let game_dir = PathBuf::from(dir_str);
                            let drive = extract_drive_key(&game_dir);
                            tasks_by_drive.entry(drive).or_default().push(
                                DriveScanTask::ManifestGame {
                                    launcher: "EA App".to_string(),
                                    game_dir,
                                    title: Some(sub_name),
                                    explicit_exe: None,
                                    credit_folder_id: first_ea_id.clone(),
                                },
                            );
                        }
                    }
                }
            }
        }

        if enabled_launchers.contains("ubisoft connect") {
            if let Ok(ubi_root) =
                hklm.open_subkey(r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs")
            {
                extra_scanned_sources += 1;
                let first_ubi_id = folders
                    .iter()
                    .find(|f| f.enabled && f.launcher == "Ubisoft Connect")
                    .map(|f| f.id.clone());
                for sub_name in ubi_root.enum_keys().flatten() {
                    if let Ok(sub) = ubi_root.open_subkey(&sub_name) {
                        let dir_str: String = sub.get_value("InstallDir").unwrap_or_default();
                        if dir_str.is_empty() {
                            continue;
                        }
                        let game_dir = PathBuf::from(dir_str);
                        let title = game_dir
                            .file_name()
                            .and_then(|s| s.to_str())
                            .map(|s| s.to_string())
                            .filter(|t| !is_ignored_title(t));
                        let drive = extract_drive_key(&game_dir);
                        tasks_by_drive.entry(drive).or_default().push(
                            DriveScanTask::ManifestGame {
                                launcher: "Ubisoft Connect".to_string(),
                                game_dir,
                                title,
                                explicit_exe: None,
                                credit_folder_id: first_ubi_id.clone(),
                            },
                        );
                    }
                }
            }
        }

        if enabled_launchers.contains("rockstar games") {
            for reg_path in [
                r"SOFTWARE\WOW6432Node\Rockstar Games",
                r"SOFTWARE\Rockstar Games",
            ] {
                if let Ok(rgl_root) = hklm.open_subkey(reg_path) {
                    extra_scanned_sources += 1;
                    let first_rgl_id = folders
                        .iter()
                        .find(|f| f.enabled && f.launcher == "Rockstar Games")
                        .map(|f| f.id.clone());
                    for sub_name in rgl_root.enum_keys().flatten() {
                        if sub_name.eq_ignore_ascii_case("Launcher")
                            || sub_name.eq_ignore_ascii_case("Rockstar Games Social Club")
                            || is_ignored_title(&sub_name)
                        {
                            continue;
                        }
                        if let Ok(sub) = rgl_root.open_subkey(&sub_name) {
                            let dir_str: String =
                                sub.get_value("InstallFolder").unwrap_or_default();
                            if dir_str.is_empty() {
                                continue;
                            }
                            let game_dir = PathBuf::from(dir_str);
                            let drive = extract_drive_key(&game_dir);
                            tasks_by_drive.entry(drive).or_default().push(
                                DriveScanTask::ManifestGame {
                                    launcher: "Rockstar Games".to_string(),
                                    game_dir,
                                    title: Some(sub_name),
                                    explicit_exe: None,
                                    credit_folder_id: first_rgl_id.clone(),
                                },
                            );
                        }
                    }
                }
            }
        }
    }

    // 4. Plan Xbox, Battle.net, EA/Ubisoft/Rockstar fallback dirs, Custom, and non-ACF folders per physical drive
    for folder in folders.iter().filter(|f| f.enabled) {
        let root = PathBuf::from(&folder.path);
        if !root.exists() || !root.is_dir() {
            continue;
        }
        let norm_lower = normalize_path_str(&root).to_lowercase();
        if folder.launcher == "Steam" && covered_steam_commons.contains(&norm_lower) {
            continue;
        }
        let drive = extract_drive_key(&root);
        tasks_by_drive
            .entry(drive)
            .or_default()
            .push(DriveScanTask::Directory {
                folder: folder.clone(),
            });
    }

    let total_tasks: usize = tasks_by_drive.values().map(Vec::len).sum();
    let all_drives: Vec<String> = tasks_by_drive.keys().cloned().collect();

    struct SharedScanState {
        results: Vec<ScannedGameProfile>,
        seen_install_keys: HashSet<String>,
        seen_ids: HashSet<String>,
        folder_counts: HashMap<String, usize>,
        scanned_folder_count: usize,
        completed_tasks: usize,
        active_drives: HashSet<String>,
    }

    let shared = Arc::new(Mutex::new(SharedScanState {
        results: Vec::new(),
        seen_install_keys: HashSet::new(),
        seen_ids: HashSet::new(),
        folder_counts: HashMap::new(),
        scanned_folder_count: extra_scanned_sources,
        completed_tasks: 0,
        active_drives: all_drives.iter().cloned().collect(),
    }));
    let on_batch_ref = &on_batch;

    let try_claim_dir = |shared_state: &Arc<Mutex<SharedScanState>>, dir: &Path| -> bool {
        let key = normalize_path_str(dir).to_lowercase();
        let Ok(mut guard) = shared_state.lock() else {
            return false;
        };
        if guard.seen_install_keys.contains(&key) {
            false
        } else {
            guard.seen_install_keys.insert(key);
            true
        }
    };

    let record_discovered = |shared_state: &Arc<Mutex<SharedScanState>>,
                             drive_key: &str,
                             scanned_dir: &Path,
                             mut profile: ScannedGameProfile| {
        let exe_key = profile.install_path.to_lowercase();
        let dir_key = normalize_path_str(scanned_dir).to_lowercase();

        let evt_opt = if let Ok(mut guard) = shared_state.lock() {
            if exe_key != dir_key && guard.seen_install_keys.contains(&exe_key) {
                None
            } else {
                guard.seen_install_keys.insert(exe_key);
                if guard.seen_ids.contains(&profile.id) {
                    let mut suffix = 2usize;
                    loop {
                        let candidate_id = format!("{}_{}", profile.id, suffix);
                        if !guard.seen_ids.contains(&candidate_id) {
                            profile.id = candidate_id;
                            break;
                        }
                        suffix += 1;
                    }
                }
                guard.seen_ids.insert(profile.id.clone());
                guard.results.push(profile.clone());
                let total_found = guard.results.len();
                let mut active: Vec<String> = guard.active_drives.iter().cloned().collect();
                active.sort();
                Some(ScanBatchProgressEvent {
                    drive_key: drive_key.to_string(),
                    scanned_path: normalize_path_str(scanned_dir),
                    game: Some(profile),
                    total_found_so_far: total_found,
                    active_drives: active,
                    completed_tasks: guard.completed_tasks,
                    total_tasks,
                })
            }
        } else {
            None
        };

        if let Some(evt) = evt_opt {
            on_batch_ref(evt);
        }
    };

    // Spawn 1 dedicated worker thread per distinct physical drive (e.g. C:, F:, G:, NAS)
    // so fast SSDs never wait on slow spinning HDDs, and no single HDD ever suffers parallel head thrashing.
    std::thread::scope(|scope| {
        for (drive_key, drive_tasks) in tasks_by_drive {
            let shared_clone = Arc::clone(&shared);
            let try_claim = &try_claim_dir;
            let record_game = &record_discovered;

            scope.spawn(move || {
                for task in drive_tasks {
                    match task {
                        DriveScanTask::SteamLibrary {
                            lib_root,
                            matching_folder_ids,
                        } => {
                            let steamapps = lib_root.join("steamapps");
                            let common = steamapps.join("common");
                            if let Ok(mut g) = shared_clone.lock() {
                                g.scanned_folder_count += 1;
                            }
                            let mut found_here = 0usize;

                            if let Ok(entries) = fs::read_dir(&steamapps) {
                                for entry in entries.flatten() {
                                    let p = entry.path();
                                    let name = p
                                        .file_name()
                                        .and_then(|s| s.to_str())
                                        .unwrap_or("")
                                        .to_lowercase();
                                    if !name.starts_with("appmanifest_") || !name.ends_with(".acf")
                                    {
                                        continue;
                                    }
                                    let Ok(content) = fs::read_to_string(&p) else {
                                        continue;
                                    };
                                    let Some(appid) = extract_vdf_value(&content, "appid") else {
                                        continue;
                                    };
                                    let Some(title) = extract_vdf_value(&content, "name") else {
                                        continue;
                                    };
                                    let Some(installdir) =
                                        extract_vdf_value(&content, "installdir")
                                    else {
                                        continue;
                                    };
                                    if is_ignored_steam_app(&appid, &title) {
                                        continue;
                                    }
                                    let game_dir = common.join(&installdir);
                                    if !game_dir.exists() || !game_dir.is_dir() {
                                        continue;
                                    }
                                    if !try_claim(&shared_clone, &game_dir) {
                                        continue;
                                    }
                                    if let Some(exe_path) =
                                        pick_primary_game_exe(&game_dir, &title, 4)
                                    {
                                        if let Some(profile) = build_profile_from_exe(
                                            &exe_path,
                                            "Steam",
                                            Some(title),
                                            Some(appid),
                                            timestamp,
                                        ) {
                                            found_here += 1;
                                            record_game(
                                                &shared_clone,
                                                &drive_key,
                                                &game_dir,
                                                profile,
                                            );
                                        }
                                    }
                                }
                            }

                            if let Ok(mut g) = shared_clone.lock() {
                                for fid in matching_folder_ids {
                                    *g.folder_counts.entry(fid).or_insert(0) += found_here;
                                }
                                g.completed_tasks += 1;
                            }
                        }

                        DriveScanTask::ManifestGame {
                            launcher,
                            game_dir,
                            title,
                            explicit_exe,
                            credit_folder_id,
                        } => {
                            if game_dir.exists() && try_claim(&shared_clone, &game_dir) {
                                let lookup_title = title.as_deref().unwrap_or("");
                                let exe_opt = explicit_exe
                                    .filter(|p| p.exists() && p.is_file())
                                    .or_else(|| pick_primary_game_exe(&game_dir, lookup_title, 4));
                                if let Some(exe) = exe_opt {
                                    if let Some(profile) = build_profile_from_exe(
                                        &exe,
                                        &launcher,
                                        title,
                                        None,
                                        timestamp,
                                    ) {
                                        if let Some(fid) = &credit_folder_id {
                                            if let Ok(mut g) = shared_clone.lock() {
                                                *g.folder_counts.entry(fid.clone()).or_insert(0) +=
                                                    1;
                                            }
                                        }
                                        record_game(&shared_clone, &drive_key, &game_dir, profile);
                                    }
                                }
                            }
                            if let Ok(mut g) = shared_clone.lock() {
                                g.completed_tasks += 1;
                            }
                        }

                        DriveScanTask::Directory { folder } => {
                            let root = PathBuf::from(&folder.path);
                            if !root.exists() || !root.is_dir() {
                                if let Ok(mut g) = shared_clone.lock() {
                                    g.completed_tasks += 1;
                                }
                                continue;
                            }
                            if let Ok(mut g) = shared_clone.lock() {
                                g.scanned_folder_count += 1;
                            }
                            let mut count_for_folder = 0usize;

                            // Single-game Custom root (e.g. D:\Games\Cyberpunk 2077 or Unreal root)
                            if folder.launcher == "Custom" && is_single_game_install_root(&root) {
                                if try_claim(&shared_clone, &root) {
                                    let folder_title = root
                                        .file_name()
                                        .and_then(|s| s.to_str())
                                        .unwrap_or("Custom Game")
                                        .to_string();
                                    if !is_ignored_title(&folder_title) {
                                        let picked = parse_xbox_game_dir(&root).or_else(|| {
                                            pick_primary_game_exe(&root, &folder_title, 4)
                                                .map(|exe| (folder_title.clone(), exe))
                                        });
                                        if let Some((resolved_title, direct_exe)) = picked {
                                            if let Some(profile) = build_profile_from_exe(
                                                &direct_exe,
                                                &folder.launcher,
                                                Some(resolved_title),
                                                None,
                                                timestamp,
                                            ) {
                                                count_for_folder += 1;
                                                record_game(
                                                    &shared_clone,
                                                    &drive_key,
                                                    &root,
                                                    profile,
                                                );
                                            }
                                        }
                                    }
                                }
                                if let Ok(mut g) = shared_clone.lock() {
                                    *g.folder_counts.entry(folder.id.clone()).or_insert(0) +=
                                        count_for_folder;
                                    g.completed_tasks += 1;
                                }
                                continue;
                            }

                            if let Ok(entries) = fs::read_dir(&root) {
                                for entry in entries.flatten() {
                                    let game_dir = entry.path();
                                    if !game_dir.is_dir() {
                                        continue;
                                    }
                                    let dir_name = game_dir
                                        .file_name()
                                        .and_then(|s| s.to_str())
                                        .unwrap_or("")
                                        .to_string();
                                    if dir_name.starts_with('.') || is_ignored_title(&dir_name) {
                                        continue;
                                    }
                                    if !try_claim(&shared_clone, &game_dir) {
                                        continue;
                                    }

                                    if folder.launcher == "Xbox" {
                                        if let Some((xbox_title, xbox_exe)) =
                                            parse_xbox_game_dir(&game_dir)
                                        {
                                            if let Some(profile) = build_profile_from_exe(
                                                &xbox_exe,
                                                "Xbox",
                                                Some(xbox_title),
                                                None,
                                                timestamp,
                                            ) {
                                                count_for_folder += 1;
                                                record_game(
                                                    &shared_clone,
                                                    &drive_key,
                                                    &game_dir,
                                                    profile,
                                                );
                                                continue;
                                            }
                                        }
                                    }

                                    if let Some(exe_path) =
                                        pick_primary_game_exe(&game_dir, &dir_name, 4)
                                    {
                                        if let Some(profile) = build_profile_from_exe(
                                            &exe_path,
                                            &folder.launcher,
                                            Some(dir_name),
                                            None,
                                            timestamp,
                                        ) {
                                            count_for_folder += 1;
                                            record_game(
                                                &shared_clone,
                                                &drive_key,
                                                &game_dir,
                                                profile,
                                            );
                                        }
                                    }
                                }
                            }

                            if let Ok(mut g) = shared_clone.lock() {
                                *g.folder_counts.entry(folder.id.clone()).or_insert(0) +=
                                    count_for_folder;
                                g.completed_tasks += 1;
                            }
                        }
                    }
                }

                // Mark this physical drive completed and notify progress listeners
                let done_evt = if let Ok(mut g) = shared_clone.lock() {
                    g.active_drives.remove(&drive_key);
                    let mut active: Vec<String> = g.active_drives.iter().cloned().collect();
                    active.sort();
                    Some(ScanBatchProgressEvent {
                        drive_key: drive_key.clone(),
                        scanned_path: drive_key,
                        game: None,
                        total_found_so_far: g.results.len(),
                        active_drives: active,
                        completed_tasks: g.completed_tasks,
                        total_tasks,
                    })
                } else {
                    None
                };
                if let Some(evt) = done_evt {
                    on_batch_ref(evt);
                }
            });
        }
    });

    let mut final_state = match Arc::try_unwrap(shared) {
        Ok(mutex) => mutex.into_inner().unwrap_or_else(|e| e.into_inner()),
        Err(arc) => {
            let guard = arc.lock().unwrap_or_else(|e| e.into_inner());
            SharedScanState {
                results: guard.results.clone(),
                seen_install_keys: HashSet::new(),
                seen_ids: HashSet::new(),
                folder_counts: guard.folder_counts.clone(),
                scanned_folder_count: guard.scanned_folder_count,
                completed_tasks: guard.completed_tasks,
                active_drives: HashSet::new(),
            }
        }
    };

    final_state
        .results
        .sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));

    ScanGamesResult {
        games: final_state.results,
        folder_counts: final_state.folder_counts,
        scanned_folder_count: final_state.scanned_folder_count,
    }
}

fn find_steam_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();

    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
        use winreg::RegKey;

        if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam") {
            if let Ok(path) = key.get_value::<String, _>("SteamPath") {
                let pb = PathBuf::from(path.replace('/', "\\"));
                if pb.exists() && !roots.contains(&pb) {
                    roots.push(pb);
                }
            }
        }
        if let Ok(key) =
            RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\WOW6432Node\Valve\Steam")
        {
            if let Ok(path) = key.get_value::<String, _>("InstallPath") {
                let pb = PathBuf::from(path);
                if pb.exists() && !roots.contains(&pb) {
                    roots.push(pb);
                }
            }
        }
    }

    for candidate in [
        r"C:\Program Files (x86)\Steam",
        r"C:\Program Files\Steam",
        r"D:\Steam",
        r"E:\Steam",
    ] {
        let pb = PathBuf::from(candidate);
        if pb.exists() && !roots.contains(&pb) {
            roots.push(pb);
        }
    }

    roots
}

fn parse_steam_library_folders(steam_root: &Path) -> Vec<PathBuf> {
    let mut libs = vec![steam_root.to_path_buf()];
    let vdf_path = steam_root.join("steamapps").join("libraryfolders.vdf");
    let Ok(content) = fs::read_to_string(&vdf_path) else {
        return libs;
    };

    for line in content.lines() {
        let trimmed = line.trim();
        let parts: Vec<&str> = trimmed.split('"').collect();
        // Format: "path"    "D:\\SteamLibrary"
        if parts.len() >= 4 && parts[1].eq_ignore_ascii_case("path") {
            let unescaped = parts[3].replace("\\\\", "\\");
            let pb = PathBuf::from(unescaped);
            if pb.exists() && !libs.contains(&pb) {
                libs.push(pb);
            }
        }
    }
    libs
}

fn extract_vdf_value(content: &str, key: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        let parts: Vec<&str> = trimmed.split('"').collect();
        if parts.len() >= 4 && parts[1].eq_ignore_ascii_case(key) {
            return Some(parts[3].to_string());
        }
    }
    None
}

#[derive(Debug, Clone)]
pub struct SteamShortcutEntry {
    pub app_name: String,
    pub exe: String,
    pub start_dir: String,
}

/// Parses Steam's binary `userdata/*/config/shortcuts.vdf` (KeyValues binary format).
pub fn parse_steam_shortcuts_vdf(bytes: &[u8]) -> Vec<SteamShortcutEntry> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    let mut depth = 0usize;
    let mut cur_name = String::new();
    let mut cur_exe = String::new();
    let mut cur_start_dir = String::new();

    fn read_cstr(buf: &[u8], pos: &mut usize) -> Option<String> {
        let rem = buf.get(*pos..)?;
        let nul = rem.iter().position(|&b| b == 0)?;
        let s = String::from_utf8_lossy(&rem[..nul]).into_owned();
        *pos += nul + 1;
        Some(s)
    }

    while pos < bytes.len() {
        let tag = bytes[pos];
        pos += 1;
        match tag {
            0x00 => {
                if read_cstr(bytes, &mut pos).is_none() {
                    break;
                }
                depth += 1;
                if depth == 2 {
                    cur_name.clear();
                    cur_exe.clear();
                    cur_start_dir.clear();
                }
            }
            0x01 => {
                let Some(key) = read_cstr(bytes, &mut pos) else {
                    break;
                };
                let Some(val) = read_cstr(bytes, &mut pos) else {
                    break;
                };
                if depth >= 2 {
                    let clean = val.trim().trim_matches('"').to_string();
                    let k = key.to_ascii_lowercase();
                    if k == "appname" {
                        cur_name = clean;
                    } else if k == "exe" {
                        cur_exe = clean;
                    } else if k == "startdir" {
                        cur_start_dir = clean;
                    }
                }
            }
            0x02 => {
                if read_cstr(bytes, &mut pos).is_none() {
                    break;
                }
                if pos + 4 > bytes.len() {
                    break;
                }
                pos += 4;
            }
            0x03 | 0x04 | 0x05 | 0x06 | 0x07 | 0x0A => {
                if read_cstr(bytes, &mut pos).is_none() {
                    break;
                }
                let skip = match tag {
                    0x07 | 0x0A => 8,
                    _ => 4,
                };
                if pos + skip > bytes.len() {
                    break;
                }
                pos += skip;
            }
            0x08 => {
                if depth == 2 && !cur_exe.is_empty() && !cur_name.is_empty() {
                    out.push(SteamShortcutEntry {
                        app_name: cur_name.clone(),
                        exe: cur_exe.clone(),
                        start_dir: cur_start_dir.clone(),
                    });
                }
                depth = depth.saturating_sub(1);
            }
            _ => break,
        }
    }

    out
}

fn parse_xbox_game_dir(game_dir: &Path) -> Option<(String, PathBuf)> {
    let content_dir = if game_dir.join("Content").is_dir() {
        game_dir.join("Content")
    } else {
        game_dir.to_path_buf()
    };

    let fallback_folder_title = game_dir
        .file_name()
        .and_then(|s| s.to_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| "Xbox Game".to_string());

    let clean_xbox_display_name = |raw: Option<String>| -> String {
        match raw {
            Some(s) if !s.trim().is_empty() && !s.trim().to_ascii_lowercase().starts_with("ms-resource:") => {
                s.trim().to_string()
            }
            _ => fallback_folder_title.clone(),
        }
    };

    let config_path = content_dir.join("MicrosoftGame.config");
    if let Ok(bytes) = fs::read(&config_path) {
        if let Ok(xml) = crate::nip_manager::decode_xml_bytes(&bytes) {
            let display_name = clean_xbox_display_name(extract_xml_attr(&xml, "DefaultDisplayName"));

            let mut cursor = xml.as_str();
            while let Some(pos) = cursor.find("<Executable") {
                cursor = &cursor[pos + 11..];
                if let Some(end) = cursor.find('>') {
                    let tag = &cursor[..end];
                    if let Some(exe_name) = extract_xml_attr(tag, "Name") {
                        let lower = exe_name.to_lowercase();
                        if !lower.contains("gamelaunchhelper") && lower.ends_with(".exe") {
                            let candidate = content_dir.join(&exe_name);
                            if candidate.exists() && candidate.is_file() {
                                return Some((display_name, candidate));
                            }
                        }
                    }
                }
            }
        }
    }

    let appx_path = content_dir.join("AppxManifest.xml");
    if let Ok(bytes) = fs::read(&appx_path) {
        if let Ok(xml) = crate::nip_manager::decode_xml_bytes(&bytes) {
            let display_name = clean_xbox_display_name(
                extract_xml_text(&xml, "DisplayName").or_else(|| extract_xml_attr(&xml, "DisplayName")),
            );
            if let Some(exe_rel) = extract_xml_attr(&xml, "Executable") {
                let lower = exe_rel.to_lowercase();
                if !lower.contains("gamelaunchhelper") && lower.ends_with(".exe") {
                    let candidate = content_dir.join(&exe_rel);
                    if candidate.exists() && candidate.is_file() {
                        return Some((display_name, candidate));
                    }
                }
            }
        }
    }

    None
}

fn extract_xml_attr(xml: &str, attr: &str) -> Option<String> {
    let pattern = format!("{attr}=\"");
    let start = xml.find(&pattern)? + pattern.len();
    let rest = &xml[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn extract_xml_text(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let rest = &xml[start..];
    let end = rest.find(&close)?;
    Some(rest[..end].trim().to_string())
}

fn is_ignored_steam_app(appid: &str, title: &str) -> bool {
    if IGNORED_STEAM_APPIDS.contains(&appid) {
        return true;
    }
    is_ignored_title(title)
}

fn is_ignored_title(title: &str) -> bool {
    let lower = title.to_lowercase();
    IGNORED_TITLE_KEYWORDS.iter().any(|k| lower.contains(k))
}

fn is_ignored_exe(exe_name_lower: &str) -> bool {
    IGNORED_EXE_SUBSTRINGS
        .iter()
        .any(|bad| exe_name_lower.contains(bad))
}

fn is_single_game_install_root(dir: &Path) -> bool {
    if let Ok(entries) = fs::read_dir(dir) {
        let mut has_engine_dir = false;
        let mut has_binaries_sub = false;
        for entry in entries.flatten() {
            let p = entry.path();
            let Some(name) = p.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let lower = name.to_lowercase();
            if p.is_file() {
                if lower.ends_with(".exe") && !is_ignored_exe(&lower) {
                    let size = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                    if size >= 256 * 1024 {
                        return true;
                    }
                }
                if matches!(
                    lower.as_str(),
                    "unityplayer.dll"
                        | "steam_api64.dll"
                        | "steam_api.dll"
                        | "nvngx_dlss.dll"
                        | "microsoftgame.config"
                ) {
                    return true;
                }
            } else if p.is_dir() {
                if lower == "engine" {
                    has_engine_dir = true;
                }
                if lower == "binaries" && p.join("Win64").is_dir() {
                    return true;
                }
                if lower == "bin" && (p.join("x64").is_dir() || p.join("x64_dx12").is_dir()) {
                    return true;
                }
                if lower == "content" && p.join("MicrosoftGame.config").is_file() {
                    return true;
                }
                if p.join("Binaries").join("Win64").is_dir() {
                    has_binaries_sub = true;
                }
            }
        }
        if has_engine_dir && has_binaries_sub {
            return true;
        }
    }
    false
}

#[derive(Debug, Default)]
struct GameTreeSnapshot {
    exe_candidates: Vec<(usize, u64, PathBuf)>,
    anti_cheat_name: Option<String>,
    dlss_sr_path: Option<PathBuf>,
    dlss_fg_path: Option<PathBuf>,
    dlss_rr_path: Option<PathBuf>,
    has_d3d12: bool,
    has_vulkan: bool,
    has_d3d9: bool,
}

fn walk_game_tree(root: &Path, max_depth: usize) -> GameTreeSnapshot {
    let mut snap = GameTreeSnapshot::default();
    walk_game_tree_inner(root, 0, max_depth, &mut snap);
    snap
}

fn walk_game_tree_inner(
    dir: &Path,
    depth: usize,
    max_depth: usize,
    snap: &mut GameTreeSnapshot,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    const AC_MARKERS: &[(&str, &str)] = &[
        ("easyanticheat", "Easy Anti-Cheat (EAC)"),
        ("battleye", "BattlEye Anti-Cheat"),
        ("gameguard", "nProtect GameGuard"),
        ("vgk", "Riot Vanguard"),
        ("ricochet", "RICOCHET Anti-Cheat"),
        ("warden", "Blizzard Warden"),
    ];

    for entry in entries.flatten() {
        let p = entry.path();
        let Some(name) = p.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let lower = name.to_lowercase();

        if depth <= 2 && snap.anti_cheat_name.is_none() {
            for (needle, label) in AC_MARKERS {
                if lower.contains(needle) {
                    snap.anti_cheat_name = Some((*label).to_string());
                    break;
                }
            }
        }

        if p.is_file() {
            match lower.as_str() {
                "nvngx_dlss.dll" if snap.dlss_sr_path.is_none() => snap.dlss_sr_path = Some(p.clone()),
                "nvngx_dlssg.dll" if snap.dlss_fg_path.is_none() => snap.dlss_fg_path = Some(p.clone()),
                "nvngx_dlssd.dll" if snap.dlss_rr_path.is_none() => snap.dlss_rr_path = Some(p.clone()),
                "d3d12core.dll" | "d3d12.dll" => snap.has_d3d12 = true,
                "vulkan-1.dll" => snap.has_vulkan = true,
                "d3d9.dll" | "d3dx9_43.dll" if depth <= 2 => snap.has_d3d9 = true,
                _ => {}
            }

            if lower.ends_with(".exe") && !is_ignored_exe(&lower) {
                let size = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                snap.exe_candidates.push((depth, size, p));
            }
        } else if p.is_dir() && depth < max_depth {
            if matches!(
                lower.as_str(),
                "_commonredist"
                    | "redist"
                    | "directx"
                    | "vcredist"
                    | "easyanticheat"
                    | "battleye"
                    | "support"
                    | "crashreportclient"
                    | "mono"
                    | "locales"
            ) {
                continue;
            }
            walk_game_tree_inner(&p, depth + 1, max_depth, snap);
        }
    }
}

fn score_exe_from_snapshot(snap: &GameTreeSnapshot, title: &str) -> Option<PathBuf> {
    let title_slug: String = title
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_lowercase();

    let mut ranked: Vec<(i64, u64, &PathBuf)> = snap
        .exe_candidates
        .iter()
        .map(|(depth, size, p)| {
            let lower = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();

            let mut score: i64 = if *size >= 2_000_000 {
                40
            } else if *size >= 300_000 {
                15
            } else {
                -50
            };

            if lower.contains("-win64-shipping.exe") {
                score += 120;
            }
            let exe_stem: String = lower
                .trim_end_matches(".exe")
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect();
            if !title_slug.is_empty() && exe_stem == title_slug {
                score += 150;
            } else if !title_slug.is_empty()
                && exe_stem.len() >= 3
                && (title_slug.contains(&exe_stem) || exe_stem.contains(&title_slug))
            {
                score += 55;
            }
            if *depth == 0 {
                score += 20;
            }
            let path_norm = p.to_string_lossy().to_lowercase().replace('/', "\\");
            if path_norm.contains("binaries\\win64") {
                score += 50;
            }
            (score, *size, p)
        })
        .collect();

    ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    ranked.into_iter().next().map(|(_, _, p)| p.clone())
}

/// Finds the primary game executable inside `game_dir` via a single-pass walk.
fn pick_primary_game_exe(game_dir: &Path, title: &str, max_depth: usize) -> Option<PathBuf> {
    let snap = walk_game_tree(game_dir, max_depth);
    score_exe_from_snapshot(&snap, title)
}

fn short_path_hash(path_str: &str) -> u32 {
    let mut hash: u32 = 2_166_136_261;
    for b in path_str.to_lowercase().bytes() {
        hash ^= b as u32;
        hash = hash.wrapping_mul(16_777_619);
    }
    hash & 0x00FF_FFFF
}

pub fn build_profile_from_exe(
    exe_path: &Path,
    launcher: &str,
    explicit_title: Option<String>,
    steam_app_id: Option<String>,
    timestamp: &str,
) -> Option<ScannedGameProfile> {
    if !exe_path.exists() {
        return None;
    }
    let exe_name = exe_path.file_name()?.to_str()?.to_string();
    let exe_dir = exe_path.parent()?.to_path_buf();
    let inspect_root = find_game_root_from_exe(&exe_dir);
    let snap = walk_game_tree(&inspect_root, 4);

    let title = explicit_title
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| {
            exe_name
                .trim_end_matches(".exe")
                .trim_end_matches(".EXE")
                .replace('_', " ")
        });

    let install_path_norm = normalize_path_str(&exe_dir);
    let id = format!(
        "game_{}_{:06x}",
        slugify(&format!("{}_{}", title, exe_name)),
        short_path_hash(&install_path_norm)
    );
    let pe = crate::dlss5::inspect_pe_executable(exe_path);
    let app_paths = crate::storage::AppPaths::resolve();
    let disk_inspection = crate::dlss5::inspect_game_dlss5_on_disk_with_pe(
        &app_paths,
        &id,
        &install_path_norm,
        &exe_name,
        Some(&pe),
        Some((
            snap.dlss_sr_path.as_deref(),
            snap.dlss_fg_path.as_deref(),
            snap.dlss_rr_path.as_deref(),
        )),
    );

    let manifest_path = exe_dir.join(crate::dlss5::MANIFEST_FILE);
    let vanilla_had_dlss_backup = fs::read_to_string(&manifest_path)
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|val| {
            val.get("backedUpFiles")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter().any(|x| {
                        x.as_str()
                            .map(|s| s.eq_ignore_ascii_case("nvngx_dlss.dll"))
                            .unwrap_or(false)
                    })
                })
        })
        .unwrap_or(false);

    let has_dlss_mod_marker = manifest_path.exists() || exe_dir.join("nvngx_dlssnr.dll").exists();
    let has_native_dlss = if has_dlss_mod_marker {
        vanilla_had_dlss_backup
    } else {
        snap.dlss_sr_path.is_some()
    };

    let api = if pe.is_valid_pe && !pe.imported_dlls.is_empty() {
        crate::dlss5::infer_api_from_pe_and_dir(&pe, &exe_dir).unwrap_or_else(|| {
            detect_graphics_api_from_snapshot(&snap, has_native_dlss)
        })
    } else {
        detect_graphics_api_from_snapshot(&snap, has_native_dlss)
    };

    let (is_multiplayer, anti_cheat_name) =
        detect_multiplayer_and_anticheat_from_snapshot(&snap, steam_app_id.as_deref());

    let default_stack = match (api.as_str(), has_native_dlss) {
        ("DX12", true) => "renodx",
        ("DX12", false) => "dlss5_feeder_lumenite",
        ("DX11", _) => "optiscaler_dx12_bridge",
        ("Vulkan", _) => "dlss5_feeder_lumenite",
        _ => "dxvk_dlss5_feeder",
    };

    let is_active_dlss5 = disk_inspection.installed && !is_multiplayer;

    Some(ScannedGameProfile {
        id,
        title,
        executable: exe_name,
        launcher: launcher.to_string(),
        install_path: install_path_norm,
        api,
        exe_architecture: Some(pe.architecture),
        has_native_dlss,
        is_multiplayer,
        anti_cheat_name,
        steam_app_id,
        custom_artwork_url: None,
        title_accent: "default".to_string(),
        genre: format!("{launcher} Title"),
        last_modified: timestamp.to_string(),
        driver_overrides: HashMap::new(),
        detected_dlss_versions: Some(disk_inspection.detected_dlss_versions),
        dlss5: GameDlss5Payload {
            enabled: is_active_dlss5,
            installed: is_active_dlss5,
            selected_dlss_sr_version: "310.9.1.0".to_string(),
            selected_dlss_fg_version: "0.110.222".to_string(),
            selected_dlss_neural_version: "5.1.0.2".to_string(),
            override_stack: default_stack.to_string(),
            upscaler_mode: "DLSS Quality".to_string(),
            neural_model_scale: 85,
            nexus222_fg_mode: "off".to_string(),
            nexus222_perf_profile: "Balanced Pacing".to_string(),
            disable_in_game_msaa_confirmed: false,
            multiplayer_override_unlocked: false,
            installed_files: disk_inspection.present_files,
            original_state_backed_up: disk_inspection.original_state_backed_up,
            restored_to_original_at: None,
            install_status: Some(disk_inspection.install_status),
            detected_stack_label: disk_inspection.detected_stack_label,
            missing_files: disk_inspection.missing_files,
            changed_files: disk_inspection.changed_files,
            mod_loaded_status: Some(disk_inspection.mod_loaded_status),
            mod_loaded_detail: disk_inspection.mod_loaded_detail,
            neural_verified_status: Some(disk_inspection.neural_verified_status),
            neural_verified_detail: disk_inspection.neural_verified_detail,
        },
    })
}

fn find_game_root_from_exe(exe_dir: &Path) -> PathBuf {
    let lower = exe_dir.to_string_lossy().to_lowercase().replace('/', "\\");
    if lower.ends_with("\\binaries\\win64") {
        if let Some(p) = exe_dir.parent().and_then(Path::parent).and_then(Path::parent) {
            return p.to_path_buf();
        }
    } else if lower.ends_with("\\bin\\x64") || lower.ends_with("\\bin\\x64_dx12") {
        if let Some(p) = exe_dir.parent().and_then(Path::parent) {
            return p.to_path_buf();
        }
    } else if lower.ends_with("\\x64") {
        if let Some(p) = exe_dir.parent() {
            return p.to_path_buf();
        }
    }
    exe_dir.to_path_buf()
}

fn detect_graphics_api_from_snapshot(snap: &GameTreeSnapshot, has_native_dlss: bool) -> String {
    if snap.has_d3d12 || has_native_dlss {
        return "DX12".to_string();
    }
    if snap.has_vulkan {
        return "Vulkan".to_string();
    }
    if snap.has_d3d9 {
        return "DX9_10".to_string();
    }
    "DX11".to_string()
}

fn detect_multiplayer_and_anticheat_from_snapshot(
    snap: &GameTreeSnapshot,
    steam_app_id: Option<&str>,
) -> (bool, Option<String>) {
    if let Some(appid) = steam_app_id {
        for (known_id, ac_name) in KNOWN_MULTIPLAYER_STEAM_APPIDS {
            if *known_id == appid {
                return (true, Some((*ac_name).to_string()));
            }
        }
    }

    if let Some(ref found_ac) = snap.anti_cheat_name {
        return (true, Some(found_ac.clone()));
    }

    (false, None)
}

pub fn slugify(input: &str) -> String {
    let mut out = String::new();
    let mut prev_underscore = false;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_underscore = false;
        } else if !prev_underscore && !out.is_empty() {
            out.push('_');
            prev_underscore = true;
        }
    }
    out.trim_end_matches('_').to_string()
}

pub fn normalize_path_str(path: &Path) -> String {
    let s = path.to_string_lossy().to_string();
    #[cfg(windows)]
    {
        s.replace('/', "\\")
    }
    #[cfg(not(windows))]
    {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_sized_file(path: &Path, size_bytes: usize) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, vec![0x4Du8; size_bytes]).unwrap();
    }

    #[test]
    fn steam_acf_scanner_finds_real_games_and_filters_helpers_and_vr_tools() {
        let tmp = std::env::temp_dir().join(format!("ngx_test_steam_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let steamapps = tmp.join("steamapps");
        let common = steamapps.join("common");
        fs::create_dir_all(&common).unwrap();

        fs::write(
            steamapps.join("appmanifest_1091500.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"1091500\"\n\t\"name\"\t\t\"Cyberpunk 2077\"\n\t\"installdir\"\t\t\"Cyberpunk 2077\"\n}\n",
        )
        .unwrap();
        let cp_bin = common.join("Cyberpunk 2077").join("bin").join("x64");
        write_sized_file(&cp_bin.join("Cyberpunk2077.exe"), 3_500_000);
        write_sized_file(&cp_bin.join("CrashReporter.exe"), 900_000);
        write_sized_file(&cp_bin.join("nvngx_dlss.dll"), 128);

        fs::write(
            steamapps.join("appmanifest_250820.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"250820\"\n\t\"name\"\t\t\"SteamVR\"\n\t\"installdir\"\t\t\"SteamVR\"\n}\n",
        )
        .unwrap();
        write_sized_file(&common.join("SteamVR").join("removeusbhelper.exe"), 600_000);

        let folders = vec![ScanFolderInput {
            id: "steam_1".to_string(),
            launcher: "Steam".to_string(),
            path: normalize_path_str(&common),
            enabled: true,
            detected_titles: 0,
            exists_on_disk: Some(true),
        }];

        let streamed_cyberpunk = std::sync::atomic::AtomicBool::new(false);
        let res = scan_all_games_streaming(&folders, "2026-12-01 12:00", |evt| {
            if let Some(ref g) = evt.game {
                if g.title == "Cyberpunk 2077" {
                    streamed_cyberpunk.store(true, std::sync::atomic::Ordering::SeqCst);
                }
            }
        });
        let _ = fs::remove_dir_all(&tmp);

        assert!(
            streamed_cyberpunk.load(std::sync::atomic::Ordering::SeqCst),
            "Streaming scanner must emit discovered Cyberpunk 2077 immediately"
        );
        let cp = res.games.iter().find(|g| g.title == "Cyberpunk 2077");
        assert!(cp.is_some(), "Must detect Cyberpunk 2077 from Steam .acf");
        let cp = cp.unwrap();
        assert_eq!(cp.executable, "Cyberpunk2077.exe");
        assert_eq!(cp.steam_app_id.as_deref(), Some("1091500"));
        assert_eq!(cp.api, "DX12");
        assert!(cp.has_native_dlss);
        assert_eq!(cp.dlss5.nexus222_perf_profile, "Balanced Pacing");
        assert!(
            !res.games.iter().any(|g| g.title.contains("SteamVR")),
            "Must never include SteamVR in game library"
        );
    }

    #[test]
    fn extract_drive_key_isolates_physical_drives_and_network_shares() {
        assert_eq!(
            extract_drive_key(Path::new(r"C:\Program Files (x86)\Steam\steamapps\common")),
            "C:"
        );
        assert_eq!(
            extract_drive_key(Path::new(r"f:\SteamLibrary\steamapps\common")),
            "F:"
        );
        assert_eq!(
            extract_drive_key(Path::new(r"\\MyHDD4\SteamLibrary\steamapps\common")),
            r"\\MYHDD4\STEAMLIBRARY"
        );
    }

    #[test]
    fn xbox_and_custom_single_game_unreal_folders_resolve_cleanly() {
        let tmp = std::env::temp_dir().join(format!("ngx_test_xbox_unreal_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);

        let xbox_root = tmp.join("XboxGames");
        let doom_content = xbox_root.join("DOOM Eternal").join("Content");
        fs::create_dir_all(&doom_content).unwrap();
        fs::write(
            doom_content.join("MicrosoftGame.config"),
            r#"<Game configVersion="1"><ShellVisuals DefaultDisplayName="DOOM Eternal"/><ExecutableList><Executable Name="gamelaunchhelper.exe"/><Executable Name="DOOMEternalx64vk.exe"/></ExecutableList></Game>"#,
        )
        .unwrap();
        write_sized_file(&doom_content.join("gamelaunchhelper.exe"), 500_000);
        write_sized_file(&doom_content.join("DOOMEternalx64vk.exe"), 4_200_000);
        write_sized_file(&doom_content.join("vulkan-1.dll"), 64);

        let wukong_root = tmp.join("BlackMythWukong");
        fs::create_dir_all(wukong_root.join("Engine").join("Binaries")).unwrap();
        write_sized_file(&wukong_root.join("b1.exe"), 350_000);
        let shipping_dir = wukong_root.join("b1").join("Binaries").join("Win64");
        write_sized_file(&shipping_dir.join("b1-Win64-Shipping.exe"), 8_000_000);
        write_sized_file(&shipping_dir.join("d3d12core.dll"), 64);

        let folders = vec![
            ScanFolderInput {
                id: "xbox_1".to_string(),
                launcher: "Xbox".to_string(),
                path: normalize_path_str(&xbox_root),
                enabled: true,
                detected_titles: 0,
                exists_on_disk: Some(true),
            },
            ScanFolderInput {
                id: "custom_wukong".to_string(),
                launcher: "Custom".to_string(),
                path: normalize_path_str(&wukong_root),
                enabled: true,
                detected_titles: 0,
                exists_on_disk: Some(true),
            },
        ];

        let res = scan_all_games(&folders, "2026-12-01 12:05");
        let _ = fs::remove_dir_all(&tmp);

        assert_eq!(res.games.len(), 2, "Expected exactly DOOM Eternal + BlackMythWukong (no duplicate Engine/b1 entries)");
        let doom = res.games.iter().find(|g| g.title == "DOOM Eternal").unwrap();
        assert_eq!(doom.executable, "DOOMEternalx64vk.exe");
        assert_eq!(doom.api, "Vulkan");

        let wukong = res.games.iter().find(|g| g.title == "BlackMythWukong").unwrap();
        assert_eq!(wukong.executable, "b1-Win64-Shipping.exe");
        assert_eq!(wukong.api, "DX12");
    }

    #[test]
    fn crash_handler_filter_preserves_crash_titled_games_and_parses_shortcuts_vdf_and_utf16_xbox() {
        assert!(!is_ignored_exe("crashbandicoot4.exe"));
        assert!(is_ignored_exe("crashreporter.exe"));
        assert!(is_ignored_exe("unitycrashhandler64.exe"));
        assert!(is_ignored_exe("crashpad_handler.exe"));

        // Construct binary VDF for Steam non-Steam shortcut
        let mut vdf = Vec::new();
        vdf.push(0x00);
        vdf.extend_from_slice(b"shortcuts\0");
        vdf.push(0x00);
        vdf.extend_from_slice(b"0\0");
        vdf.push(0x01);
        vdf.extend_from_slice(b"AppName\0");
        vdf.extend_from_slice(b"Alan Wake 2\0");
        vdf.push(0x01);
        vdf.extend_from_slice(b"Exe\0");
        vdf.extend_from_slice(b"\"D:\\Games\\Alan Wake 2\\AlanWake2.exe\"\0");
        vdf.push(0x01);
        vdf.extend_from_slice(b"StartDir\0");
        vdf.extend_from_slice(b"\"D:\\Games\\Alan Wake 2\"\0");
        vdf.push(0x08);
        vdf.push(0x08);

        let parsed = parse_steam_shortcuts_vdf(&vdf);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].app_name, "Alan Wake 2");
        assert_eq!(parsed[0].exe, r"D:\Games\Alan Wake 2\AlanWake2.exe");

        // UTF-16LE Xbox config with ms-resource: falls back to folder name cleanly
        let tmp = std::env::temp_dir().join(format!("ngx_test_utf16_xbox_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let content = tmp.join("Forza Horizon 5").join("Content");
        fs::create_dir_all(&content).unwrap();
        let xml_utf16_text = r#"<Game configVersion="1"><ShellVisuals DefaultDisplayName="ms-resource:DisplayName"/><ExecutableList><Executable Name="ForzaHorizon5.exe"/></ExecutableList></Game>"#;
        let mut bytes = vec![0xFFu8, 0xFEu8];
        for u in xml_utf16_text.encode_utf16() {
            bytes.extend_from_slice(&u.to_le_bytes());
        }
        fs::write(content.join("MicrosoftGame.config"), &bytes).unwrap();
        write_sized_file(&content.join("ForzaHorizon5.exe"), 4_000_000);

        let resolved = parse_xbox_game_dir(&tmp.join("Forza Horizon 5")).unwrap();
        assert_eq!(resolved.0, "Forza Horizon 5");
        assert_eq!(
            resolved.1.file_name().unwrap().to_str().unwrap(),
            "ForzaHorizon5.exe"
        );
        let _ = fs::remove_dir_all(&tmp);
    }
}

