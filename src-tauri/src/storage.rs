use crate::models::{
    CachedDiskInventory, DesktopInfo, GameSessionEndedEvent, LaunchGameRequest, LaunchGameResult,
};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use tauri::Emitter;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static APP_PATHS_CACHE: OnceLock<AppPaths> = OnceLock::new();
static STATE_SAVE_MUTEX: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub is_portable: bool,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub dlss_cache_dir: PathBuf,
    pub deps_cache_dir: PathBuf,
    pub profiles_dir: PathBuf,
    pub backups_dir: PathBuf,
    pub dlss_swap_backups_dir: PathBuf,
    pub artwork_dir: PathBuf,
    pub tools_dir: PathBuf,
    pub state_file: PathBuf,
}

impl AppPaths {
    pub fn resolve() -> Self {
        APP_PATHS_CACHE.get_or_init(Self::resolve_uncached).clone()
    }

    fn resolve_uncached() -> Self {
        let exe_path = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
        let exe_dir = exe_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let exe_name_lower = exe_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_lowercase();

        let sibling_portable_dir = exe_dir.join("portable_data");
        let sibling_portable_flag = exe_dir.join("portable.flag");
        let has_installed_marker = exe_dir.join("installed.mode").exists()
            || exe_dir.join("Uninstall.exe").exists();

        let exe_dir_lower = exe_dir.to_string_lossy().to_lowercase();
        let in_installed_programs = exe_dir_lower.contains("\\programs\\ngx-inspector")
            || exe_dir_lower.contains("\\program files\\")
            || exe_dir_lower.contains("\\program files (x86)\\");

        let explicitly_portable = exe_name_lower.contains("portable")
            || sibling_portable_flag.exists();

        let is_installed = (has_installed_marker || in_installed_programs) && !explicitly_portable;
        let can_use_sibling_portable = !is_installed
            && (explicitly_portable
                || sibling_portable_dir.exists()
                || is_dir_writable(&exe_dir));

        let (is_portable, data_dir) = if can_use_sibling_portable
            && fs::create_dir_all(&sibling_portable_dir).is_ok()
        {
            (true, sibling_portable_dir)
        } else if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            (false, PathBuf::from(local_app_data).join("ngx-inspector"))
        } else {
            (false, exe_dir.join("ngx-inspector-data"))
        };

        let cache_dir = data_dir.join("cache");
        let dlss_cache_dir = cache_dir.join("dlss");
        let deps_cache_dir = cache_dir.join("deps");
        let profiles_dir = data_dir.join("profiles");
        let backups_dir = data_dir.join("backups");
        let dlss_swap_backups_dir = backups_dir.join("dlss_dll_swaps");
        let artwork_dir = data_dir.join("artwork");
        let tools_dir = data_dir.join("tools");
        let state_file = data_dir.join("ngx_state.json");

        for dir in [
            &data_dir,
            &cache_dir,
            &dlss_cache_dir,
            &deps_cache_dir,
            &profiles_dir,
            &backups_dir,
            &dlss_swap_backups_dir,
            &artwork_dir,
            &tools_dir,
        ] {
            let _ = fs::create_dir_all(dir);
        }

        Self {
            is_portable,
            data_dir,
            cache_dir,
            dlss_cache_dir,
            deps_cache_dir,
            profiles_dir,
            backups_dir,
            dlss_swap_backups_dir,
            artwork_dir,
            tools_dir,
            state_file,
        }
    }

    pub fn nvidia_inspector_exe_path(&self) -> Option<PathBuf> {
        let tool_root = self.tools_dir.join("nvidiaProfileInspector");
        find_file_named_recursive(&tool_root, "nvidiaprofileinspector.exe", 3)
    }

    pub fn to_desktop_info(&self) -> DesktopInfo {
        DesktopInfo {
            version: env!("CARGO_PKG_VERSION").to_string(),
            is_portable: self.is_portable,
            data_dir: self.data_dir.to_string_lossy().to_string(),
            cache_dir: self.cache_dir.to_string_lossy().to_string(),
            profiles_dir: self.profiles_dir.to_string_lossy().to_string(),
            backups_dir: self.backups_dir.to_string_lossy().to_string(),
            tools_dir: self.tools_dir.to_string_lossy().to_string(),
            has_nvidia_inspector_tool: self.nvidia_inspector_exe_path().is_some(),
        }
    }

    /// Strict disk cache verification: an item is only reported cached if its actual
    /// usable Windows .dll / .addon64 / .fx runtime exists on disk.
    pub fn inventory_cached_items(&self) -> CachedDiskInventory {
        let mut cached_dlss_versions = Vec::new();
        if let Ok(entries) = fs::read_dir(&self.dlss_cache_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() && dir_has_any_extension(&path, &[".dll"], 3) {
                    if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                        cached_dlss_versions.push(name.to_string());
                    }
                }
            }
        }

        let mut cached_dependency_ids = Vec::new();
        if let Ok(entries) = fs::read_dir(&self.deps_cache_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let Some(dep_id) = path.file_name().and_then(|s| s.to_str()) else {
                    continue;
                };
                if is_dependency_dir_ready(dep_id, &path) {
                    cached_dependency_ids.push(dep_id.to_string());
                }
            }
        }

        CachedDiskInventory {
            cached_dlss_versions,
            cached_dependency_ids,
            has_nvidia_inspector: self.nvidia_inspector_exe_path().is_some(),
        }
    }
}

pub fn is_dependency_dir_ready(dep_id: &str, dir: &Path) -> bool {
    match dep_id {
        "nvidia_dlss_sdk" => find_file_named_recursive(dir, "nvngx_dlss.dll", 3).is_some(),
        "reshade_addon" => find_file_named_recursive(dir, "reshade64.dll", 3).is_some(),
        "optiscaler" => {
            find_file_named_recursive(dir, "optiscaler.dll", 3).is_some()
                || find_file_named_recursive(dir, "nvngx.dll", 3).is_some()
        }
        "dlss5_feeder" => {
            find_file_named_recursive(dir, "dlss5-feed.addon64", 3).is_some()
                || find_file_named_recursive(dir, "dlss5-feeder.addon64", 3).is_some()
        }
        "renodx" => {
            find_file_named_recursive(dir, "renodx-dlss5.addon64", 3).is_some()
                || find_file_named_recursive(dir, "renodx.addon64", 3).is_some()
        }
        "lumenite_fx" => dir_has_any_extension(dir, &[".fx"], 4),
        "dgvoodoo2" => find_file_named_recursive(dir, "d3d9.dll", 4).is_some(),
        _ => dir_has_any_extension(dir, &[".dll", ".addon64", ".fx", ".exe"], 3),
    }
}

pub fn load_state_json(paths: &AppPaths) -> Option<String> {
    fs::read_to_string(&paths.state_file).ok()
}

pub fn save_state_json(paths: &AppPaths, json: &str) -> Result<(), String> {
    let _guard = STATE_SAVE_MUTEX
        .lock()
        .map_err(|_| "State persistence lock poisoned.".to_string())?;
    if let Some(parent) = paths.state_file.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed creating state dir: {e}"))?;
    }
    let tmp_path = paths
        .state_file
        .with_extension(format!("json.tmp.{}", std::process::id()));
    {
        let mut file =
            fs::File::create(&tmp_path).map_err(|e| format!("Failed creating temp state file: {e}"))?;
        file.write_all(json.as_bytes())
            .map_err(|e| format!("Failed writing temp state JSON: {e}"))?;
        let _ = file.sync_all();
    }
    if let Err(err) = fs::rename(&tmp_path, &paths.state_file) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed committing state JSON atomically: {err}"));
    }
    Ok(())
}

pub fn save_custom_artwork(paths: &AppPaths, game_id: &str, bytes: &[u8]) -> Result<String, String> {
    const MAX_ARTWORK_BYTES: usize = 15 * 1024 * 1024;
    if bytes.is_empty() {
        return Err("Artwork file is empty.".to_string());
    }
    if bytes.len() > MAX_ARTWORK_BYTES {
        return Err("Artwork exceeds the 15 MB size limit.".to_string());
    }

    let ext = detect_image_extension(bytes).ok_or_else(|| {
        "Unsupported image format. Please select a PNG, JPEG, WebP, GIF, or BMP image.".to_string()
    })?;

    let mut safe_id: String = game_id
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if safe_id.is_empty() {
        safe_id = "game_artwork".to_string();
    }

    fs::create_dir_all(&paths.artwork_dir)
        .map_err(|e| format!("Failed creating artwork directory: {e}"))?;

    if let Ok(entries) = fs::read_dir(&paths.artwork_dir) {
        let prefix = format!("{safe_id}.");
        for entry in entries.flatten() {
            let p = entry.path();
            if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                if name.starts_with(&prefix) {
                    let _ = fs::remove_file(&p);
                }
            }
        }
    }

    let file_name = format!("{safe_id}.{ext}");
    let target = paths.artwork_dir.join(&file_name);
    let tmp = paths.artwork_dir.join(format!("{file_name}.tmp"));
    fs::write(&tmp, bytes).map_err(|e| format!("Failed writing custom artwork: {e}"))?;
    fs::rename(&tmp, &target).map_err(|e| format!("Failed saving custom artwork: {e}"))?;

    Ok(format!("ngx-artwork://{file_name}"))
}

pub fn remove_custom_artwork(paths: &AppPaths, game_id: &str) {
    let safe_id: String = game_id
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if safe_id.is_empty() {
        return;
    }
    let prefix = format!("{safe_id}.");
    if let Ok(entries) = fs::read_dir(&paths.artwork_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                if name.starts_with(&prefix) {
                    let _ = fs::remove_file(&p);
                }
            }
        }
    }
}

fn detect_image_extension(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("gif")
    } else if bytes.starts_with(b"BM") {
        Some("bmp")
    } else {
        None
    }
}

pub fn open_in_file_manager(target_path: &str) -> Result<(), String> {
    let trimmed = target_path.trim();
    if trimmed.is_empty() {
        return Err("Target path is empty.".to_string());
    }
    let path = PathBuf::from(trimmed);
    if !path.exists() {
        return Err(format!("Path does not exist on disk: {}", trimmed));
    }

    #[cfg(windows)]
    {
        let mut cmd = Command::new("explorer.exe");
        cmd.arg(trimmed).creation_flags(CREATE_NO_WINDOW);
        cmd.spawn()
            .map_err(|e| format!("Failed launching Windows Explorer: {e}"))?;
        return Ok(());
    }

    #[cfg(not(windows))]
    {
        let _ = Command::new("xdg-open").arg(trimmed).spawn();
        Ok(())
    }
}

pub fn open_external_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") && !trimmed.starts_with("http://") {
        return Err("Only http(s) URLs may be opened externally.".to_string());
    }
    if trimmed.chars().any(|c| c.is_control() || c == '"' || c == '\'') {
        return Err("Invalid characters in URL.".to_string());
    }

    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let verb: Vec<u16> = OsStr::new("open").encode_wide().chain([0]).collect();
        let target: Vec<u16> = OsStr::new(trimmed).encode_wide().chain([0]).collect();
        let res = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if (res as isize) <= 32 {
            return Err(format!("ShellExecuteW failed opening {trimmed} (code {})", res as isize));
        }
        return Ok(());
    }

    #[cfg(not(windows))]
    {
        let _ = Command::new("xdg-open").arg(trimmed).spawn();
        Ok(())
    }
}

/// Checks if a Windows process with the same executable filename is currently running.
pub fn is_executable_running(exe_name: &str) -> bool {
    let target_name = Path::new(exe_name.trim())
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    if target_name.is_empty() {
        return false;
    }

    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        };

        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
                return false;
            }
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut found = false;
            if Process32FirstW(snapshot, &mut entry) != 0 {
                loop {
                    let end = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let proc_name = String::from_utf16_lossy(&entry.szExeFile[..end]).to_lowercase();
                    if proc_name == target_name {
                        found = true;
                        break;
                    }
                    if Process32NextW(snapshot, &mut entry) == 0 {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snapshot);
            found
        }
    }

    #[cfg(not(windows))]
    {
        false
    }
}

fn spawn_game_exit_watcher(
    app: tauri::AppHandle,
    game_id: Option<String>,
    install_path: PathBuf,
    executable: String,
    child: Option<std::process::Child>,
) {
    if executable.trim().is_empty() {
        return;
    }
    std::thread::spawn(move || {
        if let Some(mut proc_child) = child {
            let _ = proc_child.wait();
        }
        // Wait briefly for launcher-spawned games (e.g. Steam/EA) to materialize the real exe.
        let mut saw_running = false;
        for _ in 0..45 {
            if is_executable_running(&executable) {
                saw_running = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }

        if saw_running {
            let mut miss_count = 0u8;
            // Poll every 2s up to 12 hours while the game stays running.
            for _ in 0..21_600 {
                std::thread::sleep(std::time::Duration::from_secs(2));
                if is_executable_running(&executable) {
                    miss_count = 0;
                } else {
                    miss_count = miss_count.saturating_add(1);
                    if miss_count >= 2 {
                        break;
                    }
                }
            }
        } else {
            // If launched directly and child already exited cleanly, verify logs anyway.
            std::thread::sleep(std::time::Duration::from_millis(750));
        }

        let log_res = crate::dlss5::verify_runtime_logs_summary(&install_path);
        let _ = app.emit(
            "game-session-ended",
            GameSessionEndedEvent {
                game_id,
                install_path: install_path.to_string_lossy().to_string(),
                executable,
                mod_loaded_status: log_res.mod_loaded_status,
                mod_loaded_detail: log_res.mod_loaded_detail,
                neural_verified_status: log_res.neural_verified_status,
                neural_verified_detail: log_res.neural_verified_detail,
            },
        );
    });
}

/// Launches an installed game directly from ngx-inspector.
pub fn launch_installed_game(
    req: &LaunchGameRequest,
    app_handle: Option<&tauri::AppHandle>,
) -> Result<LaunchGameResult, String> {
    let game_dir = PathBuf::from(req.install_path.trim());
    let exe_name = req.executable.trim();
    let exe_path = game_dir.join(exe_name);

    let valid_steam_id = req
        .steam_app_id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()));

    if !req.prefer_direct_exe
        && req.launcher.eq_ignore_ascii_case("Steam")
        && valid_steam_id.is_some()
    {
        let app_id = valid_steam_id.unwrap();
        let steam_uri = format!("steam://rungameid/{app_id}");

        #[cfg(windows)]
        {
            use std::ffi::OsStr;
            use std::os::windows::ffi::OsStrExt;
            use windows_sys::Win32::UI::Shell::ShellExecuteW;
            use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

            let verb: Vec<u16> = OsStr::new("open").encode_wide().chain([0]).collect();
            let target: Vec<u16> = OsStr::new(&steam_uri).encode_wide().chain([0]).collect();
            let res = unsafe {
                ShellExecuteW(
                    std::ptr::null_mut(),
                    verb.as_ptr(),
                    target.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    SW_SHOWNORMAL,
                )
            };
            if (res as isize) <= 32 {
                return Err(format!("Failed launching {} via Steam (ShellExecute code {})", req.title, res as isize));
            }
        }

        #[cfg(not(windows))]
        {
            let _ = Command::new("xdg-open").arg(&steam_uri).spawn();
        }

        crate::dlss5::record_game_launch_in_manifest(&game_dir);
        if let Some(app) = app_handle {
            spawn_game_exit_watcher(
                app.clone(),
                req.game_id.clone(),
                game_dir.clone(),
                exe_name.to_string(),
                None,
            );
        }

        return Ok(LaunchGameResult {
            success: true,
            method: "steam_protocol".to_string(),
            target: steam_uri.clone(),
            message: format!("Launching {} via Steam ({steam_uri})...", req.title),
        });
    }

    if exe_name.is_empty() || !exe_path.exists() || !exe_path.is_file() {
        return Err(format!(
            "Game executable not found on disk: {}",
            exe_path.display()
        ));
    }

    let mut cmd = Command::new(&exe_path);
    cmd.current_dir(&game_dir);
    let child = cmd
        .spawn()
        .map_err(|e| format!("Failed launching {}: {e}", exe_path.display()))?;

    crate::dlss5::record_game_launch_in_manifest(&game_dir);
    if let Some(app) = app_handle {
        spawn_game_exit_watcher(
            app.clone(),
            req.game_id.clone(),
            game_dir.clone(),
            exe_name.to_string(),
            Some(child),
        );
    }

    Ok(LaunchGameResult {
        success: true,
        method: "direct_executable".to_string(),
        target: exe_path.to_string_lossy().to_string(),
        message: format!("Launched {} ({}).", req.title, exe_name),
    })
}

pub fn find_file_named_recursive(
    dir: &Path,
    target_lower: &str,
    max_depth: usize,
) -> Option<PathBuf> {
    if !dir.exists() || !dir.is_dir() {
        return None;
    }
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                if name.to_lowercase() == target_lower {
                    return Some(p);
                }
            }
        } else if p.is_dir() && max_depth > 0 {
            if let Some(found) = find_file_named_recursive(&p, target_lower, max_depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

pub fn dir_has_any_extension(dir: &Path, exts: &[&str], max_depth: usize) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                let lower = name.to_lowercase();
                if exts.iter().any(|ext| lower.ends_with(ext)) {
                    return true;
                }
            }
        } else if p.is_dir() && max_depth > 0 && dir_has_any_extension(&p, exts, max_depth - 1) {
            return true;
        }
    }
    false
}

fn is_dir_writable(dir: &Path) -> bool {
    if !dir.exists() || !dir.is_dir() {
        return false;
    }
    let probe = dir.join(format!(".ngx_write_probe_{}", std::process::id()));
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(file) => {
            drop(file);
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

