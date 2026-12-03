use crate::downloads::sync_and_download_github_repo;
use crate::models::{ApplyNipResult, NipFileImportResult};
use crate::scanner::slugify;
use crate::storage::AppPaths;
use std::fs;
use std::path::Path;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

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

/// Launches `nvidiaProfileInspector.exe "<nip_path>" -silentImport` with native Windows UAC
/// Administrator elevation (`runas`) when ngx-inspector itself is running as standard user,
/// because NVIDIA's global DRS database (`C:\ProgramData\NVIDIA Corporation\Drs\nvdrsdb0.bin`)
/// requires Administrator write permissions.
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

    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_CANCELLED};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

    let verb_w = to_wide_null("runas");
    let file_w = to_wide_null(&exe.to_string_lossy());
    let params_str = format!("\"{}\" -silentImport", nip_path.display());
    let params_w = to_wide_null(&params_str);
    let dir_w = exe
        .parent()
        .map(|p| to_wide_null(&p.to_string_lossy()))
        .unwrap_or_else(|| to_wide_null("."));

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

        if !sei.hProcess.is_null() {
            let _ = WaitForSingleObject(sei.hProcess, 30_000);
            let mut exit_code: u32 = 0;
            let got_code = GetExitCodeProcess(sei.hProcess, &mut exit_code);
            let _ = CloseHandle(sei.hProcess);
            if got_code != 0 && exit_code != 0 {
                return ElevatedRunOutcome::FailedExitCode(exit_code);
            }
        }

        ElevatedRunOutcome::Success
    }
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

/// Runs a non-elevated read-only export of customized NVIDIA DRS profiles via `nvidiaProfileInspector.exe`
/// to `out_path` when the tool is cached on Windows. Returns `Ok(true)` if the export file was produced.
pub fn export_customized_profiles_to_temp(paths: &AppPaths, out_path: &Path) -> Result<bool, String> {
    #[cfg(windows)]
    {
        let Some(exe) = paths.nvidia_inspector_exe_path() else {
            return Ok(false);
        };
        let mut cmd = std::process::Command::new(&exe);
        cmd.arg("-exportCustomized")
            .arg(out_path)
            .creation_flags(CREATE_NO_WINDOW);
        match cmd.output() {
            Ok(out) if out.status.success() && out_path.exists() => Ok(true),
            _ => Ok(false),
        }
    }

    #[cfg(not(windows))]
    {
        let _ = (paths, out_path);
        Ok(false)
    }
}

/// Saves the generated Orbmu2k .nip XML profile to disk and applies it live to the NVIDIA
/// Windows driver via official `nvidiaProfileInspector.exe -silentImport` with UAC Administrator
/// consent (auto-fetched from https://github.com/Orbmu2k/nvidiaProfileInspector/releases if not yet cached).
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
    let inspector_exe = ensure_nvidia_inspector_exe(paths);

    #[cfg(windows)]
    if let Some(exe) = inspector_exe {
        return match run_inspector_with_uac_if_needed(&exe, &nip_path) {
            ElevatedRunOutcome::Success => Ok(ApplyNipResult {
                success: true,
                nip_path: nip_path.to_string_lossy().to_string(),
                applied_to_driver: true,
                used_inspector_tool: true,
                message: format!(
                    "Applied {file_name} directly to NVIDIA DRS driver with Administrator privileges (-silentImport)."
                ),
            }),
            ElevatedRunOutcome::UserCancelledUac => Ok(ApplyNipResult {
                success: true,
                nip_path: nip_path.to_string_lossy().to_string(),
                applied_to_driver: false,
                used_inspector_tool: true,
                message: format!(
                    "Windows UAC Administrator prompt was declined — saved {file_name} to disk without modifying NVIDIA driver settings."
                ),
            }),
            ElevatedRunOutcome::FailedExitCode(code) => Ok(ApplyNipResult {
                success: true,
                nip_path: nip_path.to_string_lossy().to_string(),
                applied_to_driver: false,
                used_inspector_tool: true,
                message: format!(
                    "Saved {file_name} to disk, but nvidiaProfileInspector returned exit code {code} (driver profile locked or unsupported)."
                ),
            }),
            ElevatedRunOutcome::LaunchError(err) => Ok(ApplyNipResult {
                success: true,
                nip_path: nip_path.to_string_lossy().to_string(),
                applied_to_driver: false,
                used_inspector_tool: false,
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
