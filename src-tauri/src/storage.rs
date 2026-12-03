use crate::models::{CachedDiskInventory, DesktopInfo, LaunchGameRequest, LaunchGameResult};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub is_portable: bool,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub dlss_cache_dir: PathBuf,
    pub deps_cache_dir: PathBuf,
    pub profiles_dir: PathBuf,
    pub backups_dir: PathBuf,
    pub tools_dir: PathBuf,
    pub state_file: PathBuf,
}

impl AppPaths {
    pub fn resolve() -> Self {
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
        let tools_dir = data_dir.join("tools");
        let state_file = data_dir.join("ngx_state.json");

        for dir in [
            &data_dir,
            &cache_dir,
            &dlss_cache_dir,
            &deps_cache_dir,
            &profiles_dir,
            &backups_dir,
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
    if let Some(parent) = paths.state_file.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed creating state dir: {e}"))?;
    }
    fs::write(&paths.state_file, json).map_err(|e| format!("Failed writing state JSON: {e}"))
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
        let mut cmd = Command::new("rundll32.exe");
        cmd.arg("url.dll,FileProtocolHandler")
            .arg(trimmed)
            .creation_flags(CREATE_NO_WINDOW);
        cmd.spawn()
            .map_err(|e| format!("Failed opening browser for {trimmed}: {e}"))?;
        return Ok(());
    }

    #[cfg(not(windows))]
    {
        let _ = Command::new("xdg-open").arg(trimmed).spawn();
        Ok(())
    }
}

/// Launches an installed game directly from ngx-inspector.
pub fn launch_installed_game(req: &LaunchGameRequest) -> Result<LaunchGameResult, String> {
    let game_dir = PathBuf::from(req.install_path.trim());
    let exe_name = req.executable.trim();
    let exe_path = game_dir.join(exe_name);

    let valid_steam_id = req
        .steam_app_id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()));

    let classic_dx9 = exe_name.eq_ignore_ascii_case("Bioshock.exe") && game_dir.join("d3d9.dll").is_file()
        && crate::dlss5::classic_bioshock(&crate::dlss5::inspect_pe_executable(&exe_path),&game_dir,exe_name,valid_steam_id)
        && fs::read(game_dir.join(crate::dlss5::MANIFEST_FILE)).ok().and_then(|data|serde_json::from_slice::<serde_json::Value>(&data).ok())
            .is_some_and(|m|m["overrideStack"]=="dxvk_dlss5_feeder");
    if !req.prefer_direct_exe
        && req.launcher.eq_ignore_ascii_case("Steam")
        && valid_steam_id.is_some()
    {
        let app_id = valid_steam_id.unwrap();
        let steam_uri = if classic_dx9 { format!("steam://run/{app_id}//-dx9/") } else { format!("steam://rungameid/{app_id}") };

        #[cfg(windows)]
        {
            let mut cmd = Command::new("explorer.exe");
            cmd.arg(&steam_uri).creation_flags(CREATE_NO_WINDOW);
            cmd.spawn()
                .map_err(|e| format!("Failed launching {} via Steam: {e}", req.title))?;
        }

        #[cfg(not(windows))]
        {
            let _ = Command::new("xdg-open").arg(&steam_uri).spawn();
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
    if classic_dx9 { cmd.arg("-dx9"); }
    cmd.current_dir(&game_dir);
    cmd.spawn()
        .map_err(|e| format!("Failed launching {}: {e}", exe_path.display()))?;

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

