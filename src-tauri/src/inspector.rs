use crate::downloads::sync_and_download_github_repo;
use crate::models::{ApplyNipResult, NgxIndicatorStatus, NipFileImportResult};
use crate::nip_manager::{decode_xml_bytes, parse_nip_xml};
use crate::nvapi::{apply_profile_via_nvapi, NvapiError};
use crate::scanner::slugify;
use crate::storage::AppPaths;
#[cfg(windows)]
use std::collections::HashSet;
use std::fs;
use std::path::Path;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const NGX_REG_SUBKEY: &str = r"SOFTWARE\NVIDIA Corporation\Global\NGXCore";
const NGX_REG_PATH_DISPLAY: &str = r"HKLM\SOFTWARE\NVIDIA Corporation\Global\NGXCore";
const NGX_INDICATOR_ON: u32 = 0x0000_0400;

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn is_current_process_elevated() -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut return_len: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut _,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut return_len,
        );
        let _ = CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

#[cfg(windows)]
enum ElevatedRunOutcome {
    Success,
    UserCancelledUac,
    FailedExitCode(u32),
    LaunchError(String),
}

#[cfg(windows)]
fn run_elevated_command(exe: &Path, params_str: &str, work_dir: &Path) -> ElevatedRunOutcome {
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_CANCELLED, WAIT_OBJECT_0, WAIT_TIMEOUT,
    };
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

    let verb_w = to_wide_null("runas");
    let file_w = to_wide_null(&exe.to_string_lossy());
    let params_w = to_wide_null(params_str);
    let dir_w = to_wide_null(&work_dir.to_string_lossy());

    unsafe {
        let mut sei: SHELLEXECUTEINFOW = std::mem::zeroed();
        sei.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        sei.fMask = SEE_MASK_NOCLOSEPROCESS;
        sei.lpVerb = verb_w.as_ptr();
        sei.lpFile = file_w.as_ptr();
        sei.lpParameters = params_w.as_ptr();
        sei.lpDirectory = dir_w.as_ptr();
        sei.nShow = SW_HIDE;

        if ShellExecuteExW(&mut sei) == 0 {
            let err = GetLastError();
            if err == ERROR_CANCELLED {
                return ElevatedRunOutcome::UserCancelledUac;
            }
            return ElevatedRunOutcome::LaunchError(format!("Win32 error code {err}"));
        }

        if sei.hProcess.is_null() {
            return ElevatedRunOutcome::LaunchError(
                "UAC launch did not yield a trackable process handle.".to_string(),
            );
        }

        let wait_status = WaitForSingleObject(sei.hProcess, 45_000);
        if wait_status != WAIT_OBJECT_0 {
            let _ = CloseHandle(sei.hProcess);
            return if wait_status == WAIT_TIMEOUT {
                ElevatedRunOutcome::LaunchError(
                    "Timed out waiting for elevated process after 45 seconds.".to_string(),
                )
            } else {
                ElevatedRunOutcome::LaunchError(format!(
                    "WaitForSingleObject failed (status {wait_status})."
                ))
            };
        }

        let mut exit_code: u32 = 1;
        let got_code = GetExitCodeProcess(sei.hProcess, &mut exit_code);
        let _ = CloseHandle(sei.hProcess);
        if got_code == 0 {
            return ElevatedRunOutcome::LaunchError(
                "Could not read exit code from elevated process.".to_string(),
            );
        }
        if exit_code != 0 {
            return ElevatedRunOutcome::FailedExitCode(exit_code);
        }

        ElevatedRunOutcome::Success
    }
}

/// Launches `nvidiaProfileInspector.exe "<nip_path>" -silentImport` with native Windows UAC
/// Administrator elevation (`runas`) when ngx-inspector itself is running as standard user.
#[cfg(windows)]
fn run_inspector_with_uac_if_needed(exe: &Path, nip_path: &Path) -> ElevatedRunOutcome {
    if is_current_process_elevated() {
        let mut cmd = std::process::Command::new(exe);
        cmd.arg(nip_path)
            .arg("-silentImport")
            .creation_flags(CREATE_NO_WINDOW);
        return match cmd.output() {
            Ok(out) if out.status.success() => ElevatedRunOutcome::Success,
            Ok(out) => ElevatedRunOutcome::FailedExitCode(out.status.code().unwrap_or(1) as u32),
            Err(e) => ElevatedRunOutcome::LaunchError(e.to_string()),
        };
    }

    let params_str = format!("\"{}\" -silentImport", nip_path.display());
    let work_dir = exe.parent().unwrap_or_else(|| Path::new("."));
    run_elevated_command(exe, &params_str, work_dir)
}

/// Locates cached `nvidiaProfileInspector.exe` or fetches it from Orbmu2k/nvidiaProfileInspector releases.
pub fn ensure_nvidia_inspector_exe(paths: &AppPaths) -> Option<std::path::PathBuf> {
    match paths.nvidia_inspector_exe_path() {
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
    }
}

/// Runs a non-elevated read-only export of customized NVIDIA DRS profiles via `nvidiaProfileInspector.exe`.
/// NPI writes `CustomProfiles_*.nip` in its working directory, so this snapshots existing files,
/// runs `-exportCustomized`, moves the generated file to `out_path`, and deletes temp artifacts.
pub fn export_customized_profiles_to_temp(paths: &AppPaths, out_path: &Path) -> Result<bool, String> {
    #[cfg(windows)]
    {
        let Some(exe) = paths.nvidia_inspector_exe_path() else {
            return Ok(false);
        };
        let work_dir = exe.parent().unwrap_or_else(|| Path::new("."));
        let pre_existing: HashSet<String> = fs::read_dir(work_dir)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|name| {
                let lower = name.to_ascii_lowercase();
                lower.starts_with("customprofiles") && lower.ends_with(".nip")
            })
            .collect();

        let mut cmd = std::process::Command::new(&exe);
        cmd.current_dir(work_dir)
            .arg("-exportCustomized")
            .creation_flags(CREATE_NO_WINDOW);
        let Ok(out) = cmd.output() else {
            return Ok(false);
        };
        if !out.status.success() {
            return Ok(false);
        }

        if out_path.exists() {
            return Ok(true);
        }

        let mut newest: Option<(std::time::SystemTime, std::path::PathBuf)> = None;
        if let Ok(entries) = fs::read_dir(work_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                let lower = name.to_ascii_lowercase();
                if lower.starts_with("customprofiles")
                    && lower.ends_with(".nip")
                    && !pre_existing.contains(&name)
                {
                    let p = entry.path();
                    let mtime = fs::metadata(&p)
                        .and_then(|m| m.modified())
                        .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                    if newest.as_ref().map(|(t, _)| mtime > *t).unwrap_or(true) {
                        newest = Some((mtime, p));
                    }
                }
            }
        }

        if let Some((_, generated_path)) = newest {
            let copied = fs::copy(&generated_path, out_path).is_ok();
            let _ = fs::remove_file(&generated_path);
            return Ok(copied && out_path.exists());
        }

        Ok(false)
    }

    #[cfg(not(windows))]
    {
        let _ = (paths, out_path);
        Ok(false)
    }
}

pub fn apply_nip_profile_to_driver(
    paths: &AppPaths,
    game_title: &str,
    nip_xml: &str,
) -> Result<ApplyNipResult, String> {
    apply_nip_profile_to_driver_with_mode(paths, game_title, nip_xml, false)
}

/// Saves the generated Orbmu2k `.nip` XML profile to disk and applies it live via native
/// NVAPI DRS (`nvapi64.dll`), automatically falling back to `nvidiaProfileInspector.exe -silentImport`
/// with Windows UAC elevation if NVAPI write permissions require Administrator elevation.
pub fn apply_nip_profile_to_driver_with_mode(
    paths: &AppPaths,
    game_title: &str,
    nip_xml: &str,
    delete_unlisted: bool,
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

    // Fast path: write directly through native NVAPI DRS API (zero subprocess / UAC when permitted).
    if let Ok(profiles) = parse_nip_xml(nip_xml) {
        if !profiles.is_empty() {
            let mut applied_all = true;
            let mut last_err: Option<NvapiError> = None;
            for prof in &profiles {
                if let Err(err) = apply_profile_via_nvapi(prof, delete_unlisted) {
                    applied_all = false;
                    last_err = Some(err);
                    break;
                }
            }
            if applied_all {
                return Ok(ApplyNipResult {
                    success: true,
                    nip_path: nip_path.to_string_lossy().to_string(),
                    applied_to_driver: true,
                    used_inspector_tool: false,
                    backend_used: "nvapi_drs".to_string(),
                    message: format!(
                        "Applied {file_name} directly via native NVAPI DRS (no restart required)."
                    ),
                });
            }
            let _ = last_err;
        }
    }

    // Fallback: official Orbmu2k nvidiaProfileInspector.exe with UAC elevation
    let inspector_exe = ensure_nvidia_inspector_exe(paths);

    #[cfg(windows)]
    if let Some(exe) = inspector_exe {
        return match run_inspector_with_uac_if_needed(&exe, &nip_path) {
            ElevatedRunOutcome::Success => Ok(ApplyNipResult {
                success: true,
                nip_path: nip_path.to_string_lossy().to_string(),
                applied_to_driver: true,
                used_inspector_tool: true,
                backend_used: "nvidia_profile_inspector".to_string(),
                message: format!(
                    "Applied {file_name} to NVIDIA DRS driver via nvidiaProfileInspector (-silentImport)."
                ),
            }),
            ElevatedRunOutcome::UserCancelledUac => Ok(ApplyNipResult {
                success: true,
                nip_path: nip_path.to_string_lossy().to_string(),
                applied_to_driver: false,
                used_inspector_tool: true,
                backend_used: "xml_only".to_string(),
                message: format!(
                    "Windows UAC Administrator prompt was declined — saved {file_name} to disk without modifying NVIDIA driver settings."
                ),
            }),
            ElevatedRunOutcome::FailedExitCode(code) => Ok(ApplyNipResult {
                success: true,
                nip_path: nip_path.to_string_lossy().to_string(),
                applied_to_driver: false,
                used_inspector_tool: true,
                backend_used: "xml_only".to_string(),
                message: format!(
                    "Saved {file_name} to disk, but nvidiaProfileInspector returned exit code {code} (driver profile locked or unsupported)."
                ),
            }),
            ElevatedRunOutcome::LaunchError(err) => Ok(ApplyNipResult {
                success: true,
                nip_path: nip_path.to_string_lossy().to_string(),
                applied_to_driver: false,
                used_inspector_tool: false,
                backend_used: "xml_only".to_string(),
                message: format!(
                    "Saved {file_name} to disk. Could not elevate nvidiaProfileInspector.exe ({err})."
                ),
            }),
        };
    }

    #[cfg(not(windows))]
    {
        let _ = inspector_exe;
        let _ = Path::new("");
    }

    Ok(ApplyNipResult {
        success: true,
        nip_path: nip_path.to_string_lossy().to_string(),
        applied_to_driver: false,
        used_inspector_tool: false,
        backend_used: "xml_only".to_string(),
        message: format!(
            "Saved {} to {}. Download Orbmu2k/nvidiaProfileInspector via Dependencies to apply live.",
            file_name,
            paths.profiles_dir.display()
        ),
    })
}

/// Reads the NVIDIA NGX Core ShowDlssIndicator DWORD (`0x400` = Enabled, `0` = Disabled).
pub fn get_ngx_dlss_indicator() -> Result<NgxIndicatorStatus, String> {
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};
        use winreg::RegKey;

        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        let raw_value = match hklm.open_subkey_with_flags(NGX_REG_SUBKEY, KEY_READ) {
            Ok(key) => key.get_value::<u32, _>("ShowDlssIndicator").unwrap_or(0),
            Err(_) => 0,
        };
        let enabled = raw_value == NGX_INDICATOR_ON || raw_value == 1;
        return Ok(NgxIndicatorStatus {
            enabled,
            raw_value,
            registry_path: format!(r"{NGX_REG_PATH_DISPLAY}\ShowDlssIndicator"),
            requires_admin: !is_current_process_elevated(),
            message: if enabled {
                format!("NGX On-Screen DLSS Indicator is active (0x{raw_value:X}).")
            } else {
                "NGX On-Screen DLSS Indicator is off.".to_string()
            },
        });
    }

    #[cfg(not(windows))]
    {
        Ok(NgxIndicatorStatus {
            enabled: false,
            raw_value: 0,
            registry_path: format!(r"{NGX_REG_PATH_DISPLAY}\ShowDlssIndicator"),
            requires_admin: false,
            message: "Windows Registry NGX indicator is unavailable on non-Windows hosts."
                .to_string(),
        })
    }
}

/// Toggles the global Windows Registry NVIDIA DLSS on-screen indicator (`ShowDlssIndicator`).
pub fn set_ngx_dlss_indicator(enabled: bool) -> Result<NgxIndicatorStatus, String> {
    let target_dword: u32 = if enabled { NGX_INDICATOR_ON } else { 0 };

    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_SET_VALUE};
        use winreg::RegKey;

        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        let direct_res = hklm
            .open_subkey_with_flags(NGX_REG_SUBKEY, KEY_SET_VALUE)
            .or_else(|_| hklm.create_subkey(NGX_REG_SUBKEY).map(|(k, _)| k))
            .and_then(|key| key.set_value("ShowDlssIndicator", &target_dword));

        if direct_res.is_ok() {
            return get_ngx_dlss_indicator();
        }

        // Standard user requires UAC elevation to write HKLM\SOFTWARE\NVIDIA Corporation\Global\NGXCore
        let reg_exe = Path::new(r"C:\Windows\System32\reg.exe");
        let params = format!(
            "add \"{NGX_REG_PATH_DISPLAY}\" /v ShowDlssIndicator /t REG_DWORD /d {target_dword} /f"
        );
        match run_elevated_command(reg_exe, &params, Path::new(r"C:\Windows\System32")) {
            ElevatedRunOutcome::Success => return get_ngx_dlss_indicator(),
            ElevatedRunOutcome::UserCancelledUac => {
                return Err(
                    "Windows UAC Administrator permission was declined — ShowDlssIndicator was not changed."
                        .to_string(),
                );
            }
            ElevatedRunOutcome::FailedExitCode(code) => {
                return Err(format!(
                    "Elevated reg.exe failed setting ShowDlssIndicator (exit code {code})."
                ));
            }
            ElevatedRunOutcome::LaunchError(err) => {
                return Err(format!("Could not elevate reg.exe to update NGX registry: {err}"));
            }
        }
    }

    #[cfg(not(windows))]
    {
        let _ = target_dword;
        Err("Updating Windows HKLM Registry requires Windows.".to_string())
    }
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

    let bytes = fs::read(&path).map_err(|e| format!("Failed reading {}: {e}", path.display()))?;
    let content = decode_xml_bytes(&bytes)?;
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("imported.nip")
        .to_string();

    Ok(Some(NipFileImportResult { file_name, content }))
}
