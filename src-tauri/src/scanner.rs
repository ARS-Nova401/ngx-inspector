use crate::models::{
    GameDlss5Payload, ScanFolderInput, ScanGamesResult, ScannedGameProfile,
};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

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
    "crash",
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
            enabled: default_enabled && exists || default_enabled,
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

pub fn scan_all_games(folders: &[ScanFolderInput], timestamp: &str) -> ScanGamesResult {
    let mut results: Vec<ScannedGameProfile> = Vec::new();
    let mut seen_install_keys: HashSet<String> = HashSet::new();
    let mut folder_counts: HashMap<String, usize> = HashMap::new();
    let mut scanned_folder_count = 0usize;

    let enabled_launchers: HashSet<String> = folders
        .iter()
        .filter(|f| f.enabled)
        .map(|f| f.launcher.to_lowercase())
        .collect();

    // 1. Steam ACF Manifest Scanner (most accurate: gets real title, real Steam AppID for cover art, and exact installdir)
    if enabled_launchers.contains("steam") {
        let mut steam_lib_roots: Vec<PathBuf> = Vec::new();
        for root in find_steam_roots() {
            for lib in parse_steam_library_folders(&root) {
                if !steam_lib_roots.contains(&lib) {
                    steam_lib_roots.push(lib);
                }
            }
        }
        // Also derive steam library root whether user pointed to ...\steamapps\common, ...\steamapps, or the library root itself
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
            let common = steamapps.join("common");
            if !steamapps.exists() {
                continue;
            }
            scanned_folder_count += 1;
            let mut found_here = 0usize;

            if let Ok(entries) = fs::read_dir(&steamapps) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    let name = p
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_lowercase();
                    if !name.starts_with("appmanifest_") || !name.ends_with(".acf") {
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
                    let Some(installdir) = extract_vdf_value(&content, "installdir") else {
                        continue;
                    };

                    if is_ignored_steam_app(&appid, &title) {
                        continue;
                    }

                    let game_dir = common.join(&installdir);
                    if !game_dir.exists() || !game_dir.is_dir() {
                        continue;
                    }

                    let key = normalize_path_str(&game_dir).to_lowercase();
                    if seen_install_keys.contains(&key) {
                        continue;
                    }

                    if let Some(exe_path) = pick_primary_game_exe(&game_dir, &title, 4) {
                        if let Some(profile) = build_profile_from_exe(
                            &exe_path,
                            "Steam",
                            Some(title),
                            Some(appid),
                            timestamp,
                        ) {
                            seen_install_keys.insert(key);
                            results.push(profile);
                            found_here += 1;
                        }
                    }
                }
            }

            let common_key = normalize_path_str(&common).to_lowercase();
            for f in folders.iter().filter(|f| f.enabled && f.launcher == "Steam") {
                if normalize_path_str(Path::new(&f.path)).to_lowercase() == common_key {
                    *folder_counts.entry(f.id.clone()).or_insert(0) += found_here;
                }
            }
        }
    }

    // 2. Epic Games Manifest Scanner (C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests\*.item)
    if enabled_launchers.contains("epic games") {
        let manifests_dir = PathBuf::from(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests");
        if manifests_dir.exists() {
            scanned_folder_count += 1;
            let mut epic_found = 0usize;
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
                    if !game_dir.exists() {
                        continue;
                    }
                    let key = normalize_path_str(&game_dir).to_lowercase();
                    if seen_install_keys.contains(&key) {
                        continue;
                    }

                    let launch_exe = json
                        .get("LaunchExecutable")
                        .and_then(|v| v.as_str())
                        .map(|rel| game_dir.join(rel))
                        .filter(|p| p.exists() && p.is_file());

                    let exe_path =
                        launch_exe.or_else(|| pick_primary_game_exe(&game_dir, &display_name, 4));

                    if let Some(exe) = exe_path {
                        if let Some(profile) = build_profile_from_exe(
                            &exe,
                            "Epic Games",
                            Some(display_name),
                            None,
                            timestamp,
                        ) {
                            seen_install_keys.insert(key);
                            results.push(profile);
                            epic_found += 1;
                        }
                    }
                }
            }
            if let Some(first_epic) = folders.iter().find(|f| f.enabled && f.launcher == "Epic Games")
            {
                *folder_counts.entry(first_epic.id.clone()).or_insert(0) += epic_found;
            }
        }
    }

    // 3. GOG Registry Scanner
    #[cfg(windows)]
    if enabled_launchers.contains("gog") {
        use winreg::enums::HKEY_LOCAL_MACHINE;
        use winreg::RegKey;
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        if let Ok(gog_root) = hklm.open_subkey(r"SOFTWARE\WOW6432Node\GOG.com\Games") {
            let mut gog_found = 0usize;
            for sub_name in gog_root.enum_keys().flatten() {
                if let Ok(sub) = gog_root.open_subkey(&sub_name) {
                    let path_str: String = sub.get_value("path").unwrap_or_default();
                    let exe_str: String = sub.get_value("exe").unwrap_or_default();
                    let title: String = sub.get_value("gameName").unwrap_or_default();
                    if path_str.is_empty() || is_ignored_title(&title) {
                        continue;
                    }
                    let game_dir = PathBuf::from(&path_str);
                    if !game_dir.exists() {
                        continue;
                    }
                    let key = normalize_path_str(&game_dir).to_lowercase();
                    if seen_install_keys.contains(&key) {
                        continue;
                    }
                    let exe_path = if !exe_str.is_empty() && Path::new(&exe_str).exists() {
                        Some(PathBuf::from(&exe_str))
                    } else {
                        pick_primary_game_exe(&game_dir, &title, 4)
                    };
                    if let Some(exe) = exe_path {
                        if let Some(profile) = build_profile_from_exe(
                            &exe,
                            "GOG",
                            if title.is_empty() { None } else { Some(title) },
                            None,
                            timestamp,
                        ) {
                            seen_install_keys.insert(key);
                            results.push(profile);
                            gog_found += 1;
                        }
                    }
                }
            }
            if let Some(first_gog) = folders.iter().find(|f| f.enabled && f.launcher == "GOG") {
                *folder_counts.entry(first_gog.id.clone()).or_insert(0) += gog_found;
            }
        }
    }

    // 4. Generic Directory Scanner for Xbox (MicrosoftGame.config), Battle.net, Custom, and any remaining folders
    for folder in folders.iter().filter(|f| f.enabled) {
        let root = PathBuf::from(&folder.path);
        if !root.exists() || !root.is_dir() {
            continue;
        }
        scanned_folder_count += 1;
        let mut count_for_folder = 0usize;

        // First check if a Custom folder ITSELF is a single game's install root (e.g. D:\Games\Cyberpunk 2077 or Unreal root)
        if folder.launcher == "Custom" && is_single_game_install_root(&root) {
            let root_key = normalize_path_str(&root).to_lowercase();
            if !seen_install_keys.contains(&root_key) {
                let folder_title = root
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Custom Game")
                    .to_string();
                if !is_ignored_title(&folder_title) {
                    let picked = parse_xbox_game_dir(&root)
                        .or_else(|| {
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
                            seen_install_keys.insert(root_key);
                            results.push(profile);
                            count_for_folder += 1;
                            *folder_counts.entry(folder.id.clone()).or_insert(0) += count_for_folder;
                            continue;
                        }
                    }
                }
            } else {
                continue;
            }
        }

        // Scan each immediate subdirectory as an installed game folder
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
                let key = normalize_path_str(&game_dir).to_lowercase();
                if seen_install_keys.contains(&key) {
                    continue;
                }

                // Special XboxGames handling: parse Content/MicrosoftGame.config to get real game .exe & display name
                if folder.launcher == "Xbox" {
                    if let Some((xbox_title, xbox_exe)) = parse_xbox_game_dir(&game_dir) {
                        if let Some(profile) = build_profile_from_exe(
                            &xbox_exe,
                            "Xbox",
                            Some(xbox_title),
                            None,
                            timestamp,
                        ) {
                            seen_install_keys.insert(key);
                            results.push(profile);
                            count_for_folder += 1;
                            continue;
                        }
                    }
                }

                if let Some(exe_path) = pick_primary_game_exe(&game_dir, &dir_name, 4) {
                    if let Some(profile) = build_profile_from_exe(
                        &exe_path,
                        &folder.launcher,
                        Some(dir_name),
                        None,
                        timestamp,
                    ) {
                        seen_install_keys.insert(key);
                        results.push(profile);
                        count_for_folder += 1;
                    }
                }
            }
        }

        *folder_counts.entry(folder.id.clone()).or_insert(0) += count_for_folder;
    }

    results.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));

    ScanGamesResult {
        games: results,
        folder_counts,
        scanned_folder_count,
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

fn parse_xbox_game_dir(game_dir: &Path) -> Option<(String, PathBuf)> {
    let content_dir = if game_dir.join("Content").is_dir() {
        game_dir.join("Content")
    } else {
        game_dir.to_path_buf()
    };

    let config_path = content_dir.join("MicrosoftGame.config");
    if let Ok(xml) = fs::read_to_string(&config_path) {
        let display_name = extract_xml_attr(&xml, "DefaultDisplayName")
            .or_else(|| {
                game_dir
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_else(|| "Xbox Game".to_string());

        // Scan all <Executable ... Name="..." /> tags and skip gamelaunchhelper.exe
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

    None
}

fn extract_xml_attr(xml: &str, attr: &str) -> Option<String> {
    let pattern = format!("{attr}=\"");
    let start = xml.find(&pattern)? + pattern.len();
    let rest = &xml[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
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

/// Finds the real primary game executable inside a game's installation folder.
/// Prefers Unreal `*-Win64-Shipping.exe`, title-matching binaries, and largest non-helper `.exe`.
fn pick_primary_game_exe(game_dir: &Path, title: &str, max_depth: usize) -> Option<PathBuf> {
    let mut candidates: Vec<(i64, u64, PathBuf)> = Vec::new();
    collect_exe_candidates(game_dir, 0, max_depth, title, &mut candidates);
    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    candidates.into_iter().next().map(|(_, _, p)| p)
}

fn collect_exe_candidates(
    dir: &Path,
    depth: usize,
    max_depth: usize,
    title: &str,
    out: &mut Vec<(i64, u64, PathBuf)>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let title_slug: String = title
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_lowercase();

    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            let Some(name) = p.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let lower = name.to_lowercase();
            if !lower.ends_with(".exe") || is_ignored_exe(&lower) {
                continue;
            }
            let size = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            // Ignore tiny stub executables (< 200 KB) unless nothing else exists
            let mut score: i64 = if size >= 2_000_000 {
                40
            } else if size >= 300_000 {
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
            if !title_slug.is_empty()
                && exe_stem.len() >= 3
                && (title_slug.contains(&exe_stem) || exe_stem.contains(&title_slug))
            {
                score += 65;
            }
            if depth == 0 {
                score += 20;
            }
            let path_norm = p.to_string_lossy().to_lowercase().replace('/', "\\");
            if path_norm.contains("binaries\\win64") {
                score += 50;
            }

            out.push((score, size, p));
        } else if p.is_dir() && depth < max_depth {
            let folder_lower = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            if matches!(
                folder_lower.as_str(),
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
            collect_exe_candidates(&p, depth + 1, max_depth, title, out);
        }
    }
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

    let title = explicit_title
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| {
            exe_name
                .trim_end_matches(".exe")
                .trim_end_matches(".EXE")
                .replace('_', " ")
        });

    let id = format!(
        "game_{}",
        slugify(&format!("{}_{}", title, exe_name))
    );

    let install_path_norm = normalize_path_str(&exe_dir);
    let pe = crate::dlss5::inspect_pe_executable(exe_path);
    let disk_inspection = crate::dlss5::inspect_game_dlss5_on_disk(
        &crate::storage::AppPaths::resolve(),
        &id,
        &install_path_norm,
        &exe_name,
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
        has_file_recursive(&inspect_root, "nvngx_dlss.dll", 4)
            || has_file_recursive(&exe_dir, "nvngx_dlss.dll", 1)
    };

    let api = if pe.is_valid_pe && !pe.imported_dlls.is_empty() {
        crate::dlss5::infer_api_from_pe_and_dir(&pe, &exe_dir)
            .unwrap_or_else(|| detect_graphics_api(&inspect_root, &exe_dir, has_native_dlss))
    } else {
        detect_graphics_api(&inspect_root, &exe_dir, has_native_dlss)
    };

    let (is_multiplayer, anti_cheat_name) =
        detect_multiplayer_and_anticheat(&inspect_root, steam_app_id.as_deref());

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
        },
    })
}

fn find_game_root_from_exe(exe_dir: &Path) -> PathBuf {
    // Walk up out of Binaries/Win64 or bin/x64 to inspect the full game directory for EAC/DLSS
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

fn detect_graphics_api(root: &Path, exe_dir: &Path, has_native_dlss: bool) -> String {
    if has_file_recursive(root, "d3d12core.dll", 3)
        || has_file_recursive(exe_dir, "d3d12.dll", 1)
        || has_native_dlss
    {
        return "DX12".to_string();
    }
    if has_file_recursive(root, "vulkan-1.dll", 3) {
        return "Vulkan".to_string();
    }
    if has_file_recursive(root, "d3d9.dll", 2) || has_file_recursive(root, "d3dx9_43.dll", 2) {
        return "DX9_10".to_string();
    }
    "DX11".to_string()
}

fn detect_multiplayer_and_anticheat(
    root: &Path,
    steam_app_id: Option<&str>,
) -> (bool, Option<String>) {
    if let Some(appid) = steam_app_id {
        for (known_id, ac_name) in KNOWN_MULTIPLAYER_STEAM_APPIDS {
            if *known_id == appid {
                return (true, Some((*ac_name).to_string()));
            }
        }
    }

    let markers: &[(&str, &str)] = &[
        ("easyanticheat", "Easy Anti-Cheat (EAC)"),
        ("battleye", "BattlEye Anti-Cheat"),
        ("gameguard", "nProtect GameGuard"),
        ("vgk", "Riot Vanguard"),
        ("ricochet", "RICOCHET Anti-Cheat"),
        ("warden", "Blizzard Warden"),
    ];

    if let Some(found_ac) = scan_dir_for_anticheat(root, markers, 2) {
        return (true, Some(found_ac));
    }

    (false, None)
}

fn scan_dir_for_anticheat(
    dir: &Path,
    markers: &[(&str, &str)],
    max_depth: usize,
) -> Option<String> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
            let lower = name.to_lowercase();
            for (needle, label) in markers {
                if lower.contains(needle) {
                    return Some((*label).to_string());
                }
            }
        }
        if p.is_dir() && max_depth > 0 {
            if let Some(found) = scan_dir_for_anticheat(&p, markers, max_depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

fn has_file_recursive(dir: &Path, file_lower: &str, max_depth: usize) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                if name.to_lowercase() == file_lower {
                    return true;
                }
            }
        } else if p.is_dir() && max_depth > 0 {
            if has_file_recursive(&p, file_lower, max_depth - 1) {
                return true;
            }
        }
    }
    false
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

        let res = scan_all_games(&folders, "2026-12-01 12:00");
        let _ = fs::remove_dir_all(&tmp);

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
}

