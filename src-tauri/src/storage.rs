use crate::models::{CachedDiskInventory, DesktopInfo};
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

        // Portable mode triggers automatically if running the portable binary name,
        // if portable.flag or portable_data/ sits beside the exe, or outside %LOCALAPPDATA%\Programs.
        let in_installed_programs = exe_dir
            .to_string_lossy()
            .to_lowercase()
            .contains("\\programs\\ngx-inspector");

        let is_portable = exe_name_lower.contains("portable")
            || sibling_portable_dir.exists()
            || sibling_portable_flag.exists()
            || !in_installed_programs;

        let data_dir = if is_portable {
            sibling_portable_dir
        } else if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            PathBuf::from(local_app_data).join("ngx-inspector")
        } else {
            exe_dir.join("ngx-inspector-data")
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

    pub fn inventory_cached_items(&self) -> CachedDiskInventory {
        let mut cached_dlss_versions = Vec::new();
        if let Ok(entries) = fs::read_dir(&self.dlss_cache_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() && dir_has_files(&path) {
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
                if path.is_dir() && dir_has_files(&path) {
                    if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                        cached_dependency_ids.push(name.to_string());
                    }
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

pub fn find_file_named_recursive(dir: &Path, target_lower: &str, max_depth: usize) -> Option<PathBuf> {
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

fn dir_has_files(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            return true;
        }
        if p.is_dir() && dir_has_files(&p) {
            return true;
        }
    }
    false
}
