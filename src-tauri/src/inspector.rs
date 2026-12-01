use crate::downloads::sync_and_download_github_repo;
use crate::models::{ApplyNipResult, NipFileImportResult};
use crate::scanner::slugify;
use crate::storage::AppPaths;
use std::fs;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Saves the generated Orbmu2k .nip XML profile to disk and applies it live to the NVIDIA
/// Windows driver via official `nvidiaProfileInspector.exe -silentImport` (auto-fetched from
/// https://github.com/Orbmu2k/nvidiaProfileInspector/releases if not yet cached).
pub fn apply_nip_profile_to_driver(
    paths: &AppPaths,
    game_title: &str,
    nip_xml: &str,
) -> Result<ApplyNipResult, String> {
    let slug = slugify(game_title);
    let file_name = if slug.is_empty() {
        "profile.nip".to_string()
    } else {
        format!("{slug}.nip")
    };
    let nip_path = paths.profiles_dir.join(&file_name);
    fs::write(&nip_path, nip_xml)
        .map_err(|e| format!("Failed writing .nip profile to {}: {e}", nip_path.display()))?;

    // Ensure official Orbmu2k nvidiaProfileInspector.exe is available in local tools cache
    let inspector_exe = match paths.nvidia_inspector_exe_path() {
        Some(existing) => Some(existing),
        None => {
            let _ = sync_and_download_github_repo(
                paths,
                "nvidiaProfileInspector",
                "Orbmu2k/nvidiaProfileInspector",
                true,
            );
            paths.nvidia_inspector_exe_path()
        }
    };

    #[cfg(windows)]
    if let Some(exe) = inspector_exe {
        let mut cmd = Command::new(&exe);
        cmd.arg(&nip_path)
            .arg("-silentImport")
            .creation_flags(CREATE_NO_WINDOW);

        match cmd.output() {
            Ok(out) if out.status.success() => {
                return Ok(ApplyNipResult {
                    success: true,
                    nip_path: nip_path.to_string_lossy().to_string(),
                    applied_to_driver: true,
                    used_inspector_tool: true,
                    message: format!(
                        "Applied {} directly to NVIDIA DRS driver via nvidiaProfileInspector.exe (-silentImport).",
                        file_name
                    ),
                });
            }
            Ok(out) => {
                let err_txt = String::from_utf8_lossy(&out.stderr).trim().to_string();
                return Ok(ApplyNipResult {
                    success: true,
                    nip_path: nip_path.to_string_lossy().to_string(),
                    applied_to_driver: false,
                    used_inspector_tool: true,
                    message: format!(
                        "Saved {} to disk, but nvidiaProfileInspector returned exit code {:?} ({}).",
                        file_name,
                        out.status.code(),
                        if err_txt.is_empty() { "driver profile locked or unsupported" } else { &err_txt }
                    ),
                });
            }
            Err(e) => {
                return Ok(ApplyNipResult {
                    success: true,
                    nip_path: nip_path.to_string_lossy().to_string(),
                    applied_to_driver: false,
                    used_inspector_tool: false,
                    message: format!(
                        "Saved {} to disk. Could not launch nvidiaProfileInspector.exe: {e}",
                        file_name
                    ),
                });
            }
        }
    }

    #[cfg(not(windows))]
    let _ = inspector_exe;

    Ok(ApplyNipResult {
        success: true,
        nip_path: nip_path.to_string_lossy().to_string(),
        applied_to_driver: false,
        used_inspector_tool: false,
        message: format!(
            "Saved {} to {}. Download Orbmu2k/nvidiaProfileInspector via Dependencies to apply live.",
            file_name,
            paths.profiles_dir.display()
        ),
    })
}

pub fn export_nip_with_dialog(default_name: &str, nip_xml: &str) -> Result<Option<String>, String> {
    let Some(path) = rfd::FileDialog::new()
        .set_title("Export NVIDIA Profile Inspector (.nip)")
        .set_file_name(default_name)
        .add_filter("NVIDIA Inspector Profile", &["nip"])
        .save_file()
    else {
        return Ok(None);
    };

    fs::write(&path, nip_xml)
        .map_err(|e| format!("Failed saving .nip file to {}: {e}", path.display()))?;

    Ok(Some(path.to_string_lossy().to_string()))
}

pub fn import_nip_with_dialog() -> Result<Option<NipFileImportResult>, String> {
    let Some(path) = rfd::FileDialog::new()
        .set_title("Import NVIDIA Profile Inspector (.nip)")
        .add_filter("NVIDIA Inspector Profile", &["nip", "xml"])
        .pick_file()
    else {
        return Ok(None);
    };

    let content = fs::read_to_string(&path)
        .map_err(|e| format!("Failed reading {}: {e}", path.display()))?;
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("imported.nip")
        .to_string();

    Ok(Some(NipFileImportResult { file_name, content }))
}
