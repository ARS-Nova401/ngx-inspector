#[path = "external.rs"]
pub mod external;
use crate::downloads;
use crate::models::{
    Dlss5DiskInspection, Dlss5InstallProgressEvent, Dlss5OperationResult, InstallDlss5Request,
};
use crate::scanner::slugify;
use crate::storage::AppPaths;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

static INSTALL_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub const MANIFEST_FILE: &str = ".ngx-inspector-manifest.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StagedManifest {
    game_id: String,
    override_stack: String,
    exe_architecture: String,
    dlss_sr_version: String,
    dlss_neural_version: String,
    staged_files: Vec<String>,
    #[serde(default)]
    staged_relative_paths: Vec<String>,
    #[serde(default)]
    borrowed_files: Vec<String>,
    #[serde(default)]
    staged_dirs: Vec<String>,
    backed_up_files: Vec<String>,
    backup_dir: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Runtimes {
    sr: String,
    nr: String,
    sr_aliases: Vec<String>,
    nr_aliases: Vec<String>,
}

fn runtimes() -> &'static Runtimes {
    static DATA: std::sync::OnceLock<Runtimes> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../../src/data/installer-runtimes.json"))
            .expect("installer runtime catalog")
    })
}

const RECEIPT: &str = "restoration-v1.json";
const RECOVERY: &str = "Original restoration records are unavailable or inconsistent. Preserve these files. Use the original mod manager; Steam verification repairs distributed files and may leave added mods.";

#[derive(Serialize, Deserialize)]
struct Receipt {
    game_dir: PathBuf,
    manifest_digest: String,
    originals: std::collections::BTreeMap<String, String>,
    binaries: std::collections::BTreeMap<String, String>,
}

fn linked(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    meta.file_type().is_symlink()
}

fn restoration(paths: &AppPaths, game_id: &str, dir: &Path) -> Result<StagedManifest, String> {
    let backup = paths.backups_dir.join(slugify(game_id));
    let manifest = dir.join(MANIFEST_FILE);
    if slugify(game_id).is_empty()
        || backup.ancestors().any(linked)
        || dir.ancestors().any(linked)
        || linked(&manifest)
        || linked(&backup.join(RECEIPT))
    {
        return Err(RECOVERY.into());
    }
    let check = || -> Option<StagedManifest> {
        let receipt: Receipt =
            serde_json::from_slice(&fs::read(backup.join(RECEIPT)).ok()?).ok()?;
        if receipt.game_dir != dir.canonicalize().ok()?
            || digest_file(&manifest).ok()? != receipt.manifest_digest
        {
            return None;
        }
        let m: StagedManifest = serde_json::from_slice(&fs::read(manifest).ok()?).ok()?;
        if m.game_id != game_id
            || Path::new(&m.backup_dir) != backup
            || m.staged_relative_paths.is_empty()
            || receipt.originals.len() != m.backed_up_files.len()
        {
            return None;
        }
        for name in m
            .staged_relative_paths
            .iter()
            .chain(&m.borrowed_files)
            .chain(&m.backed_up_files)
        {
            let rel = Path::new(name);
            if name.is_empty()
                || !rel
                    .components()
                    .all(|c| matches!(c, std::path::Component::Normal(_)))
                || rel.ancestors().any(|part| linked(&dir.join(part)))
            {
                return None;
            }
        }
        for (name, hash) in &receipt.binaries {
            let file = dir.join(name);
            if file.exists() && digest_file(&file).ok()? != *hash {
                return None;
            }
        }
        for name in &m.backed_up_files {
            if linked(&backup.join(name))
                || digest_file(&backup.join(name)).ok()? != *receipt.originals.get(name)?
            {
                return None;
            }
        }
        Some(m)
    };
    check().ok_or_else(|| RECOVERY.into())
}

#[derive(Debug, Clone)]
pub struct PeInspection {
    /// "x64" or "x86"
    pub architecture: String,
    pub is_valid_pe: bool,
    profile_imports: [bool; 3],
    pub imported_dlls: Vec<String>,
}

/// Pure-Rust Windows PE header & Import Directory inspector.
/// Determines exact executable bitness (`0x8664` x64 vs `0x014c` x86) and imported graphics/system DLLs.
pub fn inspect_pe_executable(exe_path: &Path) -> PeInspection {
    let fallback_arch = infer_arch_from_folder(exe_path.parent().unwrap_or_else(|| Path::new(".")));
    let Ok(bytes) = fs::read(exe_path) else {
        return PeInspection {
            architecture: fallback_arch,
            is_valid_pe: false,
            profile_imports: [false; 3],
            imported_dlls: Vec::new(),
        };
    };

    if bytes.len() < 0x100 || bytes[0] != 0x4D || bytes[1] != 0x5A {
        return PeInspection {
            architecture: fallback_arch,
            is_valid_pe: false,
            profile_imports: [false; 3],
            imported_dlls: Vec::new(),
        };
    }

    let pe_offset =
        u32::from_le_bytes([bytes[0x3C], bytes[0x3D], bytes[0x3E], bytes[0x3F]]) as usize;
    if pe_offset + 24 > bytes.len() || &bytes[pe_offset..pe_offset + 4] != b"PE\0\0" {
        return PeInspection {
            architecture: fallback_arch,
            is_valid_pe: false,
            profile_imports: [false; 3],
            imported_dlls: Vec::new(),
        };
    }

    let machine = u16::from_le_bytes([bytes[pe_offset + 4], bytes[pe_offset + 5]]);
    let num_sections = u16::from_le_bytes([bytes[pe_offset + 6], bytes[pe_offset + 7]]) as usize;
    let opt_header_size =
        u16::from_le_bytes([bytes[pe_offset + 20], bytes[pe_offset + 21]]) as usize;

    let architecture = match machine {
        0x014C => "x86".to_string(),
        0x8664 => "x64".to_string(),
        _ => "unsupported".to_string(),
    };

    let opt_offset = pe_offset + 24;
    if opt_offset + opt_header_size > bytes.len() || opt_header_size < 96 {
        return PeInspection {
            architecture,
            is_valid_pe: true,
            profile_imports: [false; 3],
            imported_dlls: Vec::new(),
        };
    }

    let magic = u16::from_le_bytes([bytes[opt_offset], bytes[opt_offset + 1]]);
    let import_dir_offset = match magic {
        0x020B => opt_offset + 112 + 8, // PE32+ (64-bit) DataDirectory[1]
        0x010B => opt_offset + 96 + 8,  // PE32  (32-bit) DataDirectory[1]
        _ => {
            return PeInspection {
                architecture,
                is_valid_pe: true,
                profile_imports: [false; 3],
                imported_dlls: Vec::new(),
            };
        }
    };

    if import_dir_offset + 8 > opt_offset + opt_header_size {
        return PeInspection {
            architecture,
            is_valid_pe: true,
            profile_imports: [false; 3],
            imported_dlls: Vec::new(),
        };
    }

    let sections_offset = opt_offset + opt_header_size;
    let mut sections: Vec<(u32, u32, u32, u32)> = Vec::new();
    for s in 0..num_sections {
        let sh = sections_offset + s * 40;
        if sh + 40 > bytes.len() {
            break;
        }
        let virt_size =
            u32::from_le_bytes([bytes[sh + 8], bytes[sh + 9], bytes[sh + 10], bytes[sh + 11]]);
        let virt_addr = u32::from_le_bytes([
            bytes[sh + 12],
            bytes[sh + 13],
            bytes[sh + 14],
            bytes[sh + 15],
        ]);
        let raw_size = u32::from_le_bytes([
            bytes[sh + 16],
            bytes[sh + 17],
            bytes[sh + 18],
            bytes[sh + 19],
        ]);
        let raw_ptr = u32::from_le_bytes([
            bytes[sh + 20],
            bytes[sh + 21],
            bytes[sh + 22],
            bytes[sh + 23],
        ]);
        sections.push((virt_addr, virt_size.max(raw_size), raw_ptr, raw_size));
    }

    // Every directory, descriptor, thunk and string stays within its mapped raw section.
    let mapped = |rva: u32| -> Option<&[u8]> {
        for &(va, _, raw, size) in &sections {
            if rva >= va && rva - va < size {
                let start = raw.checked_add(rva - va)? as usize;
                let end = (raw.checked_add(size)? as usize).min(bytes.len());
                return bytes.get(start..end);
            }
        }
        None
    };
    fn word(data: &[u8], offset: usize) -> Option<u32> {
        Some(u32::from_le_bytes(
            data.get(offset..offset + 4)?.try_into().ok()?,
        ))
    }
    fn name(data: &[u8]) -> Option<&str> {
        let end = data.iter().take(256).position(|&b| b == 0)?;
        std::str::from_utf8(&data[..end]).ok()
    }
    let directories = import_dir_offset - 8;
    let count = word(&bytes, directories - 4).unwrap_or(0) as usize;
    let mut imported_dlls = Vec::new();
    let mut profile_imports = [false; 3];
    for (index, stride) in [(1, 20), (13, 32)] {
        let dir = directories + index * 8;
        if index >= count || dir + 8 > opt_offset + opt_header_size {
            continue;
        }
        let rva = word(&bytes, dir).unwrap_or(0);
        let size = word(&bytes, dir + 4).unwrap_or(0) as usize;
        let Some(table) = mapped(rva).and_then(|data| data.get(..size)) else {
            continue;
        };
        for descriptor in table.chunks_exact(stride).take(1024) {
            if descriptor.iter().all(|&v| v == 0) {
                break;
            }
            let delay = index == 13;
            // Legacy VA-mode delay descriptors cannot establish the profiled RVA route.
            if delay && word(descriptor, 0) != Some(1) {
                continue;
            }
            let name_rva = word(descriptor, if delay { 4 } else { 12 }).unwrap_or(0);
            let Some(dll) = mapped(name_rva).and_then(name) else {
                continue;
            };
            let dll = dll.to_ascii_lowercase();
            if !dll.ends_with(".dll") {
                continue;
            }
            if !imported_dlls.contains(&dll) {
                imported_dlls.push(dll.clone());
            }
            let (slot, symbol) = match (delay, dll.as_str()) {
                (false, "d3d9.dll") => (0, "Direct3DCreate9"),
                (false, "d3d11.dll") => (1, "D3D11CreateDevice"),
                (true, "dxgi.dll") => (2, "CreateDXGIFactory1"),
                _ => continue,
            };
            if magic != 0x010b {
                continue;
            }
            let thunk = word(descriptor, if delay { 16 } else { 0 }).unwrap_or(0);
            if let Some(thunks) = mapped(thunk) {
                for entry in thunks.chunks_exact(4).take(4096) {
                    let value = word(entry, 0).unwrap_or(0);
                    if value == 0 {
                        break;
                    }
                    if value & 0x80000000 == 0
                        && mapped(value).and_then(|d| d.get(2..)).and_then(name) == Some(symbol)
                    {
                        profile_imports[slot] = true;
                        break;
                    }
                }
            }
        }
    }

    PeInspection {
        architecture,
        is_valid_pe: true,
        profile_imports,
        imported_dlls,
    }
}

fn infer_arch_from_folder(dir: &Path) -> String {
    let dir_lower = dir.to_string_lossy().to_lowercase();
    if dir_lower.contains("win32")
        || dir_lower.contains("x86")
            && !dir_lower.contains("x86_64")
            && !dir_lower.contains("(x86)")
    {
        return "x86".to_string();
    }
    if dir.join("bink2w32.dll").exists()
        || dir.join("binkw32.dll").exists()
        || (dir.join("steam_api.dll").exists() && !dir.join("steam_api64.dll").exists())
    {
        return "x86".to_string();
    }
    "x64".to_string()
}

// CD PROJEKT RED requires DX12. OptiScaler 0.8.93 documents bin/x64/dbghelp.dll.
fn cyberpunk_steam_profile(
    pe: &PeInspection,
    game_dir: &Path,
    exe: &str,
    steam_id: Option<&str>,
) -> bool {
    exe.eq_ignore_ascii_case("Cyberpunk2077.exe")
        && pe.is_valid_pe
        && pe.architecture == "x64"
        && !pe.imported_dlls.is_empty()
        && steam_id.map_or(true, |id| id == "1091500")
        && crate::scanner::matches_steam_install(game_dir, "1091500")
        && game_dir
            .ancestors()
            .zip(["x64", "bin"])
            .all(|(part, name)| {
                part.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.eq_ignore_ascii_case(name))
            })
        && game_dir
            .ancestors()
            .nth(3)
            .and_then(Path::file_name)
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("common"))
        && game_dir.join("nvngx_dlss.dll").is_file()
        && !pe
            .imported_dlls
            .iter()
            .any(|d| matches!(d.as_str(), "vulkan-1.dll" | "opengl32.dll" | "d3d9.dll"))
}

pub(crate) fn classic_bioshock(pe: &PeInspection, dir: &Path, exe: &str, id: Option<&str>) -> bool {
    exe.eq_ignore_ascii_case("Bioshock.exe")
        && pe.is_valid_pe
        && pe.architecture == "x86"
        && id.is_none_or(|id| id == "7670")
        && crate::scanner::matches_steam_install(dir, "7670")
        && dir.ends_with("Builds/Release")
        && (pe.imported_dlls.iter().any(|d| d == "d3d9.dll")
            || pe.imported_dlls.iter().any(|name| {
                let Some(version) = name
                    .strip_prefix("d3dx9_")
                    .and_then(|v| v.strip_suffix(".dll"))
                else {
                    return false;
                };
                if version.len() != 2 || !version.bytes().all(|b| b.is_ascii_digit()) {
                    return false;
                }
                let helper = dir.join(name);
                if helper.ancestors().any(linked)
                    || !helper
                        .metadata()
                        .is_ok_and(|m| m.is_file() && m.len() < 16 * 1024 * 1024)
                {
                    return false;
                }
                let dependency = inspect_pe_executable(&helper);
                dependency.is_valid_pe
                    && dependency.architecture == "x86"
                    && dependency.imported_dlls.iter().any(|d| d == "d3d9.dll")
            }))
        && !pe.imported_dlls.iter().any(|d| {
            matches!(
                d.as_str(),
                "vulkan-1.dll" | "opengl32.dll" | "d3d11.dll" | "d3d12.dll"
            )
        })
}

pub fn infer_api_from_pe_and_dir(
    pe: &PeInspection,
    game_dir: &Path,
    exe: &str,
    steam_id: Option<&str>,
) -> Option<String> {
    // A DXVK configuration plus a local D3D wrapper is evidence of a translated route.
    if game_dir.join("dxvk.conf").is_file()
        && ["d3d9.dll", "d3d11.dll", "dxgi.dll"].iter().any(|dll| {
            pe.imported_dlls.iter().any(|import| import == dll) && game_dir.join(dll).is_file()
        })
    {
        return Some("DXVK".into());
    }
    if classic_bioshock(pe, game_dir, exe, steam_id) {
        return Some("DX9_10".into());
    }
    if pe.is_valid_pe
        && pe.architecture == "x64"
        && !pe.imported_dlls.is_empty()
        && !pe
            .imported_dlls
            .iter()
            .any(|d| matches!(d.as_str(), "vulkan-1.dll" | "opengl32.dll" | "d3d9.dll"))
        && exe.eq_ignore_ascii_case("SB-Win64-Shipping.exe")
        && game_dir.ends_with("SB/Binaries/Win64")
        && steam_id.is_none_or(|id| id == "3489700")
        && crate::scanner::matches_steam_install(game_dir, "3489700")
    {
        return Some("DX12".into());
    }
    if cyberpunk_steam_profile(pe, game_dir, exe, steam_id) {
        return Some("DX12".into());
    }
    if exe.eq_ignore_ascii_case("BioshockHD.exe")
        && (steam_id == Some("409710")
            || (steam_id.is_none() && crate::scanner::matches_steam_install(game_dir, "409710")))
        && pe.architecture == "x86"
        && pe.profile_imports == [true; 3]
        && !pe.imported_dlls.iter().any(|d| {
            matches!(
                d.as_str(),
                "vulkan-1.dll" | "opengl32.dll" | "d3d12.dll" | "d3d10.dll" | "d3d10_1.dll"
            )
        })
    {
        return Some("DX11".into());
    }
    let candidates = [
        ("DX12", &["d3d12.dll"][..]),
        ("DX11", &["d3d11.dll"][..]),
        ("DX9_10", &["d3d9.dll", "d3d10.dll", "d3d10_1.dll"][..]),
        ("Vulkan", &["vulkan-1.dll"][..]),
        ("OpenGL", &["opengl32.dll"][..]),
    ];
    if pe.imported_dlls.iter().any(|d| d == "d3d9.dll")
        && pe
            .imported_dlls
            .iter()
            .any(|d| matches!(d.as_str(), "d3d10.dll" | "d3d10_1.dll"))
    {
        return None;
    }
    let mut matches = candidates.iter().filter(|(_, names)| {
        pe.imported_dlls
            .iter()
            .any(|dll| names.contains(&dll.as_str()))
    });
    let api = matches.next()?.0;
    matches.next().is_none().then(|| api.to_owned())
}

// Compare bytes to the OS-owned debugging library without loading the game DLL.
#[cfg(windows)]
fn system_dbghelp() -> Option<PathBuf> {
    let mut buf = [0u16; 32768];
    let len = unsafe {
        windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(
            buf.as_mut_ptr(),
            buf.len() as u32,
        )
    } as usize;
    (len > 0 && len < buf.len())
        .then(|| PathBuf::from(String::from_utf16_lossy(&buf[..len])).join("dbghelp.dll"))
}
#[cfg(not(windows))]
fn system_dbghelp() -> Option<PathBuf> {
    None
}

fn known_debug_library(dir: &Path) -> bool {
    let dll = dir.join("dbghelp.dll");
    dll.is_file()
        && !linked(&dll)
        && (system_dbghelp()
            .is_some_and(|reference| same_contents(&dll, &reference).unwrap_or(false))
            || signed_debug_library(&dll))
}

#[cfg(windows)]
fn signed_debug_library(file: &Path) -> bool {
    use std::{
        os::windows::process::CommandExt,
        process::{Command, Stdio},
        sync::{Mutex, OnceLock},
        time::{Duration, Instant},
    };
    static LAST: OnceLock<Mutex<Option<(String, Instant, bool)>>> = OnceLock::new();
    if file.ancestors().any(linked)
        || !file
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() <= 32 * 1024 * 1024)
    {
        return false;
    }
    let Ok(hash) = digest_file(file) else {
        return false;
    };
    let Ok(mut last) = LAST.get_or_init(|| Mutex::new(None)).lock() else {
        return false;
    };
    if let Some((prior, when, answer)) = last.as_ref() {
        if prior == &hash && when.elapsed() < Duration::from_secs(60) {
            return *answer;
        }
    }
    let Some(system) = system_dbghelp() else {
        return false;
    };
    let ps = system.with_file_name("WindowsPowerShell").join("v1.0");
    let verified = Command::new(ps.join("powershell.exe"))
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("verify-dbghelp.ps1"),
        ])
        .env("NGX_VERIFY_DEBUG_LIBRARY", file)
        .env("PSModulePath", ps.join("Modules"))
        .current_dir(&ps)
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
        && digest_file(file).is_ok_and(|now| now == hash);
    *last = Some((hash, Instant::now(), verified));
    verified
}

#[cfg(not(windows))]
fn signed_debug_library(_: &Path) -> bool {
    false
}

// Game profiles supply a documented loader. Other candidates need a PE import.
#[derive(Clone)]
struct NativeRoute {
    stack: &'static str,
    proxy: String,
}

fn native_candidates(pe: &PeInspection, dir: &Path, documented_dbghelp: bool) -> Vec<NativeRoute> {
    let mut routes = Vec::new();
    let debug = dir.join("dbghelp.dll");
    if documented_dbghelp && debug.exists() && !known_debug_library(dir) {
        return routes;
    }
    // ReShade or another unknown local graphics wrapper can affect every candidate.
    if [
        "dxgi.dll",
        "d3d11.dll",
        "d3d12.dll",
        "d3d9.dll",
        "ReShade.ini",
        "OptiScaler.ini",
    ]
    .iter()
    .any(|name| dir.join(name).exists())
    {
        return routes;
    }
    if pe.imported_dlls.iter().any(|d| d == "dxgi.dll") {
        routes.push(NativeRoute {
            stack: "renodx",
            proxy: "dxgi.dll".into(),
        });
    }
    if documented_dbghelp && !debug.exists() {
        routes.push(NativeRoute {
            stack: "optiscaler_native",
            proxy: "dbghelp.dll".into(),
        });
    }
    if !routes.iter().any(|r| r.stack == "optiscaler_native") {
        if let Some(proxy) = pick_secondary_proxy_dll(pe, dir, &HashSet::new()) {
            routes.push(NativeRoute {
                stack: "optiscaler_native",
                proxy,
            });
        }
    }
    routes.retain(|route| {
        if route.stack != "optiscaler_native" {
            return true;
        }
        OPTI_SUPPORT.iter().all(|(name, hash)| {
            let rel = Path::new(name);
            let target = dir.join(rel);
            !rel.ancestors()
                .any(|p| linked(&dir.join(p)) || (dir.join(p).is_file() && p != rel))
                && (!target.exists() || verify_pinned(&target, hash).is_ok())
        })
    });
    routes
}

fn verify_native_package(
    paths: &AppPaths,
    route: &NativeRoute,
    download: bool,
) -> Result<(), String> {
    if route.stack == "renodx" {
        ensure_package(
            paths,
            "renodx",
            "RankFTW/rhi-repo",
            &[("renodx-dlss5.addon64", RENODX)],
            download,
            || {},
        )?;
        return ensure_package(
            paths,
            "reshade_addon",
            "crosire/reshade",
            &[("ReShade64.dll", RESHADE64)],
            download,
            || {},
        );
    }
    let mut pins = OPTI_SUPPORT.to_vec();
    pins.push(("OptiScaler.dll", OPTISCALER));
    ensure_package(
        paths,
        "optiscaler",
        "jlrouzies-fr/OptiScaler-DLSSNR-PreSR-Multipass",
        &pins,
        download,
        || {},
    )
}

fn automatic_stack(api: &str, pe: &PeInspection, dir: &Path, cyberpunk: bool) -> Option<String> {
    if !pe.is_valid_pe || !matches!(pe.architecture.as_str(), "x86" | "x64") {
        return None;
    }
    if !matches!(api, "DX9_10" | "DX11" | "DX12") && !(api == "OpenGL" && pe.architecture == "x86")
    {
        return None;
    }
    if let Some(previous) = fs::read(dir.join(MANIFEST_FILE))
        .ok()
        .and_then(|raw| serde_json::from_slice::<StagedManifest>(&raw).ok())
    {
        return Some(previous.override_stack);
    }
    if api == "DX12" && pe.architecture == "x64" && dir.join("nvngx_dlss.dll").is_file() {
        return native_candidates(pe, dir, cyberpunk)
            .first()
            .map(|r| r.stack.into());
    }
    if pe.architecture == "x64" && pick_secondary_proxy_dll(pe, dir, &HashSet::new()).is_none() {
        return None;
    }
    Some(
        if api == "DX9_10" {
            "dxvk_dlss5_feeder"
        } else {
            "dlss5_dx11_bridge"
        }
        .into(),
    )
}

/// Inspects a game directory on disk to detect whether DLSS 5 Neural Rendering is:
/// - `"verified"`: Complete ngx-inspector installation with matching PE architecture & neural runtimes
/// - `"external_detected"`: Pre-existing external DLSS 5 installation (e.g. DLSS5-Feeder / RenoDX-DLSS5 / OptiScaler-NR)
/// - `"incomplete"`: Partial/broken installation (e.g. manifest or OptiScaler.ini without proxy/neural DLLs, or wrong bitness)
/// - `"not_installed"`: Clean vanilla game folder
pub fn inspect_game_dlss5_on_disk(
    paths: &AppPaths,
    game_id: &str,
    install_path: &str,
    executable: &str,
    steam_id: Option<&str>,
) -> Dlss5DiskInspection {
    let game_dir = PathBuf::from(install_path);
    let exe_path = if executable.trim().is_empty() {
        find_first_exe_in_dir(&game_dir).unwrap_or_else(|| game_dir.join("game.exe"))
    } else {
        game_dir.join(executable.trim())
    };

    let pe = inspect_pe_executable(&exe_path);
    let detected_api = infer_api_from_pe_and_dir(&pe, &game_dir, executable, steam_id)
        .unwrap_or_else(|| "Unknown".to_string());

    let cyberpunk = cyberpunk_steam_profile(&pe, &game_dir, executable, steam_id);
    let automatic_stack = automatic_stack(&detected_api, &pe, &game_dir, cyberpunk);
    let candidates = if detected_api == "DX12"
        && pe.architecture == "x64"
        && game_dir.join("nvngx_dlss.dll").is_file()
    {
        native_candidates(&pe, &game_dir, cyberpunk)
    } else {
        Vec::new()
    };
    let direct_native = automatic_stack.as_deref() == Some("optiscaler_native")
        && !game_dir.join("dxgi.dll").exists();
    let automatic_description = match (automatic_stack.as_deref(), detected_api.as_str()) {
        (Some(_),"DX9_10") if classic_bioshock(&pe,&game_dir,executable,steam_id) => "BioShock classic uses dgVoodoo + ReShade/Feeder in DX9 mode. Launch Game supplies -dx9 for this managed installation.".into(),
        (Some(_), _) if !candidates.is_empty() => {
            let selected = &candidates[0];
            let mut description=format!("Native DX12 / NGX via {}.",selected.proxy);
            if cyberpunk && known_debug_library(&game_dir) {
                description.push_str(" The existing debugging library matches Windows and stays in place.");
            }
            if let Some(next)=candidates.get(1) {description.push_str(&format!(" Package fallback: {} via {}.",next.stack,next.proxy));}
            description
        }
        (Some(_), _) if game_dir.join(MANIFEST_FILE).exists() => "Repair retains the recorded stack and loader.".into(),
        (Some(_), "DX9_10") if pe.imported_dlls.iter().any(|d| d == "d3d9.dll") => "DX9 requires the matching dgVoodoo wrapper before Feeder can use D3D11.".into(),
        (Some(_), "DX9_10") => "DX10 uses ReShade DXGI and the Feeder relay.".into(),
        (Some(_), _) if pe.architecture == "x86" => "The x86 Feeder and its x64 helper come from the same release.".into(),
        (Some(_), _) => "Selected for this renderer and executable architecture.".into(),
        (None, "DXVK" | "Vulkan") => "ReShade needs a Vulkan layer. The pinned installer has no verified per-game ReShade registration and launch route.".into(),
        (None, _) if cyberpunk && verify_pinned(&game_dir.join("dbghelp.dll"), OPTISCALER).is_ok() =>
            "Existing OptiScaler loader identified. Use its original manager to inspect or restore it before deploying another stack.".into(),
        (None, _) if cyberpunk && known_debug_library(&game_dir) =>
            "The debugging library matches Windows. No free verified alternative loader was found. Leave the library in place and launch normally.".into(),
        (None, _) if cyberpunk && game_dir.join("dbghelp.dll").exists() =>
            "Could not verify dbghelp.dll as a known compatible library. Steam builds can include it. Keep the file, review its source with Steam or the original mod manager, then verify the folder again.".into(),
        (None, "Unknown") => "The game executable has no unambiguous renderer signature or matching verified profile.".into(),
        (None, _) => "No verified route with an available loader for this renderer and architecture.".into(),
    };
    let installed_direct_loader = (detected_api == "DX12" && !game_dir.join("dxgi.dll").exists())
        .then(|| {
            [
                "dbghelp.dll",
                "winmm.dll",
                "version.dll",
                "wininet.dll",
                "winhttp.dll",
            ]
            .into_iter()
            .find(|dll| verify_pinned(&game_dir.join(dll), OPTISCALER).is_ok())
        })
        .flatten();
    let mut automatic_description = automatic_description;
    let cache_locations = [
        ("SR 310.9.1", "sr-310.9.1/nvngx_dlss.dll"),
        ("NR 310.9.16", "nr-310.9.16/nvngx_dlssnr.dll"),
    ];
    for (label, relative) in cache_locations {
        let file = paths.dlss_cache_dir.join(relative);
        automatic_description.push_str(&format!(
            " · {label} cache: {}",
            if file.is_file() {
                "present; hash checked at install"
            } else {
                "absent at pinned path"
            }
        ));
    }
    let direct_opti = installed_direct_loader.is_some();
    let proxy_dll_name = if let Some(loader) = installed_direct_loader {
        loader.to_owned()
    } else if pe.imported_dlls.iter().any(|d| d == "opengl32.dll") {
        "opengl32.dll".to_string()
    } else {
        "dxgi.dll".to_string()
    };

    let backup_dir = paths.backups_dir.join(slugify(game_id));
    let has_records = backup_dir.exists()
        && fs::read_dir(&backup_dir)
            .ok()
            .map(|mut it| it.next().is_some())
            .unwrap_or(false);

    let has_backups = restoration(paths, game_id, &game_dir).is_ok();
    let damaged_records = !has_backups && (has_records || game_dir.join(MANIFEST_FILE).exists());
    if !game_dir.exists() || !game_dir.is_dir() {
        return Dlss5DiskInspection {
            install_status: "not_installed".to_string(),
            installed: false,
            exe_architecture: pe.architecture,
            automatic_stack,
            automatic_description,
            direct_native,
            detected_api,
            proxy_dll_name,
            consumer_dll_name: None,
            detected_stack_label: None,
            present_files: Vec::new(),
            missing_files: Vec::new(),
            original_state_backed_up: has_backups,
            in_game_hotkeys: Vec::new(),
            summary: "Game installation directory was not found on disk.".to_string(),
        };
    }

    let manifest_path = game_dir.join(MANIFEST_FILE);
    let has_manifest = manifest_path.exists();

    let has_dxgi = game_dir.join("dxgi.dll").is_file();
    let has_opengl = game_dir.join("opengl32.dll").is_file();
    let has_d3d11 = game_dir.join("d3d11.dll").is_file();
    let has_proxy = direct_opti || has_dxgi || has_opengl || has_d3d11;

    // Check proxy PE architecture match if both exe and dxgi.dll are real PE binaries
    let proxy_bitness_mismatch = if has_dxgi {
        let proxy_pe = inspect_pe_executable(&game_dir.join("dxgi.dll"));
        pe.is_valid_pe && proxy_pe.is_valid_pe && proxy_pe.architecture != pe.architecture
    } else {
        false
    };

    let has_renodx64 = game_dir.join("renodx-dlss5.addon64").is_file()
        || game_dir.join("renodx.addon64").is_file();
    let has_feeder64 = game_dir.join("dlss5-feed.addon64").is_file()
        || game_dir.join("dlss5-feeder.addon64").is_file();
    let has_feeder32 = game_dir.join("dlss5-feed.addon32").is_file();
    let has_feed_fx = game_dir
        .join("reshade-shaders")
        .join("Shaders")
        .join("DLSS5_Feed.fx")
        .is_file()
        || game_dir.join("DLSS5_Feed.fx").is_file();

    let has_dlssnr_root = game_dir.join("nvngx_dlssnr.dll").is_file();
    let has_dlss_root = game_dir.join("nvngx_dlss.dll").is_file();

    let host64_dir = game_dir.join("host64");
    let has_host64_exe = host64_dir.join("dlss5-feed-host64.exe").is_file();
    let has_host64_dxgi = host64_dir.join("dxgi.dll").is_file();
    let has_host64_dlssnr = host64_dir.join("nvngx_dlssnr.dll").is_file();
    let has_host64_dlss = host64_dir.join("nvngx_dlss.dll").is_file();
    let has_host64_consumer = host64_dir.join("winmm.dll").is_file()
        || host64_dir.join("version.dll").is_file()
        || host64_dir.join("renodx-dlss5.addon64").is_file();

    let opti_ini_root = game_dir.join("OptiScaler.ini");
    let has_opti_nr_ini = opti_ini_root.is_file()
        && fs::read_to_string(&opti_ini_root)
            .map(|s| {
                let l = s.to_lowercase();
                l.contains("[dlssnr]") || l.contains("[dlss5neural]")
            })
            .unwrap_or(false);

    let secondary_consumer = [
        "winmm.dll",
        "version.dll",
        "dbghelp.dll",
        "winhttp.dll",
        "wininet.dll",
    ]
    .into_iter()
    .find(|cand| game_dir.join(cand).is_file())
    .map(String::from);

    let mut present_files = Vec::new();
    if cyberpunk && game_dir.join("dbghelp.dll").is_file() {
        present_files.push("dbghelp.dll".into());
    }
    for candidate in [
        "dxgi.dll",
        "opengl32.dll",
        "d3d9.dll",
        "winmm.dll",
        "version.dll",
        "dlss5-feed.addon64",
        "dlss5-feed.addon32",
        "dlss5-feed-helper.addon64",
        "renodx-dlss5.addon64",
        "renodx.addon64",
        "nvngx_dlssnr.dll",
        "nvngx_dlss.dll",
        "ReShade.ini",
        "ReShadePreset.ini",
        "OptiScaler.ini",
    ] {
        if game_dir.join(candidate).is_file() {
            present_files.push(candidate.to_string());
        }
    }
    for relative in [
        "reshade-shaders/Shaders/DLSS5_Feed.fx",
        "DLSS5_Feed.fx",
        "OptiScaler/amd_fidelityfx_framegeneration_dx12.dll",
        "host64/OptiScaler/amd_fidelityfx_framegeneration_dx12.dll",
    ] {
        if game_dir.join(relative).is_file() {
            present_files.push(relative.into());
        }
    }
    if has_host64_exe {
        present_files.push("host64/dlss5-feed-host64.exe".to_string());
    }
    if has_host64_dlssnr {
        present_files.push("host64/nvngx_dlssnr.dll".to_string());
    }
    if has_host64_dlss {
        present_files.push("host64/nvngx_dlss.dll".to_string());
    }
    if host64_dir.join("winmm.dll").is_file() {
        present_files.push("host64/winmm.dll".to_string());
    }

    // Determine complete valid architectures:
    let complete_32bit_host64 = pe.architecture == "x86"
        && has_proxy
        && !proxy_bitness_mismatch
        && has_feeder32
        && has_feed_fx
        && has_host64_exe
        && has_host64_dxgi
        && has_host64_dlssnr
        && has_host64_dlss
        && has_host64_consumer;

    let complete_64bit_renodx = pe.architecture == "x64"
        && has_proxy
        && !proxy_bitness_mismatch
        && has_renodx64
        && has_dlssnr_root
        && has_dlss_root;

    let complete_64bit_feeder = pe.architecture == "x64"
        && has_proxy
        && !proxy_bitness_mismatch
        && has_feeder64
        && has_feed_fx
        && has_dlssnr_root
        && has_dlss_root
        && (secondary_consumer.is_some() || has_renodx64);

    let complete_64bit_optiscaler = pe.architecture == "x64"
        && has_proxy
        && !proxy_bitness_mismatch
        && has_opti_nr_ini
        && (direct_opti
            || secondary_consumer.is_some()
            || verify_pinned(&game_dir.join("dxgi.dll"), OPTISCALER).is_ok())
        && has_dlssnr_root
        && has_dlss_root;

    let is_complete = complete_32bit_host64
        || complete_64bit_renodx
        || complete_64bit_feeder
        || complete_64bit_optiscaler;

    let mut missing = Vec::new();
    if has_manifest && !damaged_records {
        match fs::read(&manifest_path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<StagedManifest>(&bytes).ok())
        {
            Some(manifest) => {
                for rel in manifest
                    .staged_relative_paths
                    .into_iter()
                    .chain(manifest.borrowed_files)
                {
                    let relative = Path::new(&rel);
                    if !relative
                        .components()
                        .all(|c| matches!(c, std::path::Component::Normal(_)))
                        || !game_dir.join(relative).is_file()
                    {
                        missing.push(rel);
                    }
                }
            }
            None => missing.push("valid restoration manifest".into()),
        }
    }

    if is_complete && missing.is_empty() {
        let (stack_label, consumer_label, hotkeys) = if complete_32bit_host64 {
            (
                "32-bit ReShade + DLSS5-Feeder + 64-bit Neural Host (host64)".to_string(),
                Some("host64/dlss5-feed-host64.exe".to_string()),
                vec![
                    "Alt + C — Open DLSS 5 Feeder Live Menu & Neural Stats".to_string(),
                    "Home — Open ReShade Overlay & Depth Buffer Inspector".to_string(),
                ],
            )
        } else if complete_64bit_feeder {
            (
                "64-bit ReShade + DLSS5-Feeder + OptiScaler Neural Consumer".to_string(),
                secondary_consumer
                    .clone()
                    .or_else(|| Some("renodx-dlss5.addon64".to_string())),
                vec![
                    "Alt + C — Open DLSS 5 Feeder Live Menu & Neural Stats".to_string(),
                    "Home — Open ReShade Overlay & Shaders".to_string(),
                    "Insert — Open OptiScaler Upscaler & Neural Scale Menu".to_string(),
                ],
            )
        } else if complete_64bit_renodx {
            (
                "64-bit Native DX12 RenoDX + ReShade DLSS 5 Hook".to_string(),
                Some("renodx-dlss5.addon64".to_string()),
                vec!["Home — Open ReShade + RenoDX DLSS 5 Add-on Controls".to_string()],
            )
        } else {
            (
                "64-bit OptiScaler DLSS 5 Neural Rendering Hook".to_string(),
                secondary_consumer
                    .clone()
                    .or_else(|| Some("dxgi.dll".to_string())),
                if direct_opti {
                    vec!["Insert — Open OptiScaler Neural Rendering Menu".into()]
                } else {
                    vec![
                        "Insert — Open OptiScaler DLSS 5 Neural Rendering Menu".to_string(),
                        "Home — Open ReShade Overlay".to_string(),
                    ]
                },
            )
        };

        let status = if damaged_records {
            "recovery_blocked"
        } else if has_manifest {
            "verified"
        } else {
            "external_detected"
        };

        return Dlss5DiskInspection {
            install_status: status.to_string(),
            installed: true,
            exe_architecture: pe.architecture,
            automatic_stack,
            automatic_description,
            direct_native,
            detected_api,
            proxy_dll_name,
            consumer_dll_name: consumer_label,
            detected_stack_label: Some(stack_label.clone()),
            present_files,
            missing_files: Vec::new(),
            original_state_backed_up: has_backups,
            in_game_hotkeys: hotkeys,
            summary: if damaged_records {
                format!("Detected {stack_label} files. Original restoration unavailable.")
            } else if status == "verified" {
                format!("Files installed; runtime confirmation pending ({stack_label}).")
            } else {
                format!("Detected pre-existing external DLSS 5 installation in game folder ({stack_label}).")
            },
        };
    }

    // Only a managed inventory can establish expected files for an incomplete install.
    if has_manifest || damaged_records {
        return Dlss5DiskInspection {
            install_status: if damaged_records {
                "recovery_blocked"
            } else {
                "incomplete"
            }
            .into(),
            installed: false,
            exe_architecture: pe.architecture.clone(),
            automatic_stack,
            automatic_description,
            direct_native,
            detected_api,
            proxy_dll_name,
            consumer_dll_name: secondary_consumer,
            detected_stack_label: None,
            present_files,
            missing_files: missing.clone(),
            original_state_backed_up: has_backups,
            in_game_hotkeys: Vec::new(),
            summary: if damaged_records {
                "Original restoration records could not be verified. Review the files found on disk.".into()
            } else {
                format!(
                "Incomplete DLSS 5 files detected for {} executable — missing: {}. Click Repair & Install to deploy the full pipeline.",
                pe.architecture,
                missing.join(", ")
            )
            },
        };
    }

    Dlss5DiskInspection {
        install_status: "not_installed".to_string(),
        installed: false,
        exe_architecture: pe.architecture,
        automatic_stack,
        automatic_description,
        direct_native,
        detected_api,
        proxy_dll_name,
        consumer_dll_name: None,
        detected_stack_label: None,
        present_files,
        missing_files: Vec::new(),
        original_state_backed_up: has_backups,
        in_game_hotkeys: Vec::new(),
        summary: "No DLSS 5 installation detected.".to_string(),
    }
}

#[allow(dead_code)]
pub fn install_dlss5_to_game_dir(
    paths: &AppPaths,
    req: &InstallDlss5Request,
) -> Result<Dlss5OperationResult, String> {
    install_dlss5_to_game_dir_with_progress(paths, req, |_| {})
}

/// Complete 6-step DLSS 5 Neural Rendering installation workflow:
/// 1. Inspect target executable PE architecture (`x64` vs `x86`) and graphics API imports
/// 2. Verify & automatically download any missing upstream packages into local cache
/// 3. Back up original vanilla DLLs & configs safely (without overwriting prior vanilla backups)
/// 4. Deploy architecture-matched proxy hooks, ReShade add-ons, shaders, and neural runtimes (`host64/` for 32-bit games!)
/// 5. Write `ReShade.ini`, `ReShadePreset.ini` (auto-enabling `DLSS5_Feed.fx`), `OptiScaler.ini` (`[DlssNr] Enabled=true`), and restoration manifest
/// 6. Verify the deployed files on disk. Feature evaluation requires an in-game observation.
pub fn install_dlss5_to_game_dir_with_progress<F>(
    paths: &AppPaths,
    req: &InstallDlss5Request,
    on_progress: F,
) -> Result<Dlss5OperationResult, String>
where
    F: FnMut(Dlss5InstallProgressEvent),
{
    let _guard = INSTALL_LOCK
        .lock()
        .map_err(|_| "Previous installer operation was interrupted")?;
    let _process_lock = external::operation_lock(paths, Path::new(&req.install_path))?;
    install_locked(paths, req, on_progress, false)
}

fn install_locked<F: FnMut(Dlss5InstallProgressEvent)>(
    paths: &AppPaths,
    req: &InstallDlss5Request,
    mut on_progress: F,
    intake: bool,
) -> Result<Dlss5OperationResult, String> {
    let total_steps = 6usize;
    let mut emit = |step_index: usize, step_title: &str, detail: &str, status: &str| {
        on_progress(Dlss5InstallProgressEvent {
            game_id: req.game_id.clone(),
            step_index,
            total_steps,
            step_title: step_title.to_string(),
            detail: detail.to_string(),
            status: status.to_string(),
        });
    };

    let game_dir = PathBuf::from(&req.install_path);
    if !game_dir.exists() || !game_dir.is_dir() {
        return Err(format!(
            "Game executable folder does not exist on disk: {}",
            req.install_path
        ));
    }

    // STEP 1: Inspect PE Executable & Pre-Existing Disk State
    emit(
        1,
        "Inspecting Game Executable & Folder",
        "Reading Windows PE header bitness and DirectX/Vulkan import table...",
        "running",
    );

    if Path::new(&req.executable).components().count() != 1
        || !game_dir.join(&req.executable).is_file()
    {
        return Err("Select the game executable in its installation directory.".into());
    }
    let exe_path = game_dir.join(&req.executable);
    let pe = inspect_pe_executable(&exe_path);
    if !pe.is_valid_pe || !matches!(pe.architecture.as_str(), "x86" | "x64") {
        return Err("Select the actual x86 or x64 Windows game executable.".into());
    }
    let effective_api =
        infer_api_from_pe_and_dir(&pe, &game_dir, &req.executable, req.steam_app_id.as_deref())
            .ok_or("Renderer ambiguous or unknown; automatic installation unavailable.")?;
    if !matches!(effective_api.as_str(), "DX9_10" | "DX11" | "DX12")
        && !(effective_api == "OpenGL" && pe.architecture == "x86")
    {
        return Err(format!(
            "{effective_api} requires a separate integration; automatic installation unavailable."
        ));
    }
    if req.is_multiplayer
        || crate::scanner::detect_multiplayer_and_anticheat(
            &crate::scanner::find_game_root_from_exe(&game_dir),
            req.steam_app_id.as_deref(),
        )
        .0
    {
        return Err("Protected game detected; installation blocked.".into());
    }
    let is_32bit = pe.architecture == "x86";
    let primary_proxy = if effective_api == "OpenGL" {
        "opengl32.dll"
    } else {
        "dxgi.dll"
    };

    emit(
        1,
        "Inspecting Game Executable & Folder",
        &format!(
            "Detected {} executable ({}). Checking compatible loaders.",
            pe.architecture, effective_api
        ),
        "done",
    );

    let cyberpunk = effective_api == "DX12"
        && cyberpunk_steam_profile(&pe, &game_dir, &req.executable, req.steam_app_id.as_deref());
    if slugify(&req.game_id).is_empty() {
        return Err("Missing game identity".into());
    }
    if paths
        .backups_dir
        .join(slugify(&req.game_id))
        .ancestors()
        .any(linked)
        || game_dir.ancestors().any(linked)
    {
        return Err(RECOVERY.into());
    }
    let before = inspect_game_dlss5_on_disk(
        paths,
        &req.game_id,
        &req.install_path,
        &req.executable,
        req.steam_app_id.as_deref(),
    );
    if matches!(
        before.install_status.as_str(),
        "external_detected" | "recovery_blocked"
    ) {
        return Err(RECOVERY.into());
    }
    if cyberpunk
        && game_dir.join("dbghelp.dll").exists()
        && !game_dir.join(MANIFEST_FILE).exists()
        && !known_debug_library(&game_dir)
    {
        return Err(before.automatic_description);
    }
    let prior_borrowed = restoration(paths, &req.game_id, &game_dir)
        .ok()
        .map(|m| m.borrowed_files)
        .unwrap_or_default();
    let keep_existing = intake || prior_borrowed.iter().any(|p| p == "nvngx_dlss.dll");
    let shared_dxgi = keep_existing
        && !is_32bit
        && effective_api == "DX12"
        && pe.imported_dlls.iter().any(|d| d == "dxgi.dll")
        && verify_pinned(&game_dir.join("dxgi.dll"), RESHADE64).is_ok()
        && external::local_addon_config(&game_dir.join("ReShade.ini"));
    let native_routes = || {
        if shared_dxgi {
            vec![NativeRoute {
                stack: "renodx",
                proxy: "dxgi.dll".into(),
            }]
        } else {
            native_candidates(&pe, &game_dir, cyberpunk)
        }
    };
    let mut automatic;
    let req = if req.override_stack == "auto" {
        automatic = req.clone();
        automatic.override_stack = automatic_stack(&effective_api, &pe, &game_dir, cyberpunk)
            .or_else(|| shared_dxgi.then(|| "renodx".into()))
            .ok_or("No compatible automatic stack with a free imported proxy was found.")?;
        if matches!(
            automatic.override_stack.as_str(),
            "renodx" | "optiscaler_native"
        ) && !game_dir.join(MANIFEST_FILE).exists()
        {
            let mut failures = Vec::new();
            let candidates = native_routes();
            let choice=candidates.iter().find(|route| {
                emit(2,"Checking native package",&format!("{} via {}",route.stack,route.proxy),"running");
                match verify_native_package(paths,route,req.auto_download_missing) {
                    Ok(())=>true, Err(error)=>{failures.push(format!("{}: {error}",route.stack));false}
                }
            }).ok_or_else(|| format!("No verified native package and free load route: {}. RenoDX requires a DXGI import.", failures.join("; ")))?;
            automatic.override_stack = choice.stack.into();
        }
        automatic.selected_dlss_sr_version = runtimes().sr.clone();
        automatic.selected_dlss_neural_version = runtimes().nr.clone();
        &automatic
    } else {
        req
    };

    // Determine exact pipeline architecture required
    let native = matches!(req.override_stack.as_str(), "renodx" | "optiscaler_native");
    if native && (is_32bit || effective_api != "DX12" || !game_dir.join("nvngx_dlss.dll").is_file())
    {
        return Err(
            "Native routes require an x64 DX12 executable and a local DLSS runtime.".into(),
        );
    }
    let needs_feeder = !native;
    let wants_renodx_only = req.override_stack == "renodx";
    let wants_lumenite = req.override_stack == "dlss5_feeder_lumenite";
    if !native
        && !matches!(
            req.override_stack.as_str(),
            "dlss5_dx11_bridge"
                | "optiscaler_dx12_bridge"
                | "dlss5_feeder_lumenite"
                | "dxvk_dlss5_feeder"
        )
    {
        return Err("Selected stack has no verified automatic installation recipe.".into());
    }
    if (req.override_stack == "optiscaler_dx12_bridge" && effective_api != "DX11")
        || (req.override_stack == "dxvk_dlss5_feeder" && effective_api != "DX9_10")
    {
        return Err("Selected stack does not match the executable renderer.".into());
    }
    let wants_d3d9_wrapper = effective_api == "DX9_10"
        && (pe.imported_dlls.iter().any(|d| d == "d3d9.dll")
            || classic_bioshock(&pe, &game_dir, &req.executable, req.steam_app_id.as_deref()));

    // STEP 2: Verify & Auto-Fetch Required Upstream Packages
    emit(
        2,
        "Verifying & Downloading Required Runtimes",
        "Checking local NGX cache for DLSS Super Resolution, DLSS 5 Neural Runtime, ReShade, and stack add-ons...",
        "running",
    );

    let pair = runtimes();
    if !(req.selected_dlss_sr_version == pair.sr
        || pair.sr_aliases.contains(&req.selected_dlss_sr_version))
        || !(req.selected_dlss_neural_version == pair.nr
            || pair.nr_aliases.contains(&req.selected_dlss_neural_version))
    {
        return Err(
            "This recipe supports SR 310.9.1 and NR 310.9.16. Select the compatible runtimes."
                .into(),
        );
    }
    let manifest_file = game_dir.join(MANIFEST_FILE);
    let prior = if manifest_file.exists() {
        let manifest = restoration(paths, &req.game_id, &game_dir)?;
        if manifest.game_id != req.game_id || manifest.override_stack != req.override_stack {
            return Err("Restore the existing managed installation before changing stacks.".into());
        }
        if native
            && !manifest
                .borrowed_files
                .iter()
                .any(|p| p == "nvngx_dlss.dll")
            && !manifest
                .backed_up_files
                .iter()
                .any(|p| p.eq_ignore_ascii_case("nvngx_dlss.dll"))
        {
            return Err(
                "No evidence of a native DLSS runtime in the original installation.".into(),
            );
        }
        Some(manifest)
    } else {
        None
    };
    let prior_staged_set: HashSet<String> = prior
        .iter()
        .flat_map(|m| m.staged_relative_paths.iter().chain(m.staged_files.iter()))
        .map(|p| {
            p.split(" (")
                .next()
                .unwrap_or(p)
                .replace('\\', "/")
                .to_lowercase()
        })
        .collect();
    let direct_opti =
        req.override_stack == "optiscaler_native" && !prior_staged_set.contains("dxgi.dll");
    if native
        && prior.is_none()
        && !native_routes()
            .iter()
            .any(|r| r.stack == req.override_stack)
    {
        return Err("Selected native stack has no verified free loader. Verify the folder and use the automatic plan.".into());
    }
    let secondary_proxy = if direct_opti {
        if prior.is_some() {
            [
                "winmm.dll",
                "dbghelp.dll",
                "version.dll",
                "wininet.dll",
                "winhttp.dll",
            ]
            .iter()
            .find(|p| prior_staged_set.contains(**p))
            .map(|p| (*p).to_owned())
        } else {
            native_routes()
                .into_iter()
                .find(|r| r.stack == req.override_stack)
                .map(|r| r.proxy)
        }
        .ok_or("No verified native proxy remains available.")?
    } else if is_32bit || wants_renodx_only {
        String::new()
    } else {
        pick_secondary_proxy_dll(&pe, &game_dir, &prior_staged_set)
            .ok_or("No free imported DLL name for OptiScaler; automatic hook unavailable.")?
    };

    for name in [
        "dxgi.dll",
        "opengl32.dll",
        "d3d9.dll",
        "d3d11.dll",
        "d3d10.dll",
        "d3d10_1.dll",
        "ReShade.ini",
        "OptiScaler.ini",
        "nvngx.dll_dlssnr.dll",
    ] {
        if shared_dxgi && matches!(name, "dxgi.dll" | "ReShade.ini") {
            continue;
        }
        if game_dir.join(name).exists() && !prior_staged_set.contains(&name.to_lowercase()) {
            return Err(format!(
                "Existing unmanaged {name}; wrapper compatibility unknown."
            ));
        }
    }
    for entry in fs::read_dir(&game_dir).map_err(|e| e.to_string())? {
        let name = entry
            .map_err(|e| e.to_string())?
            .file_name()
            .to_string_lossy()
            .to_lowercase();
        if (name.ends_with(".addon32") || name.ends_with(".addon64"))
            && !prior_staged_set.contains(&name)
        {
            return Err(format!(
                "Unmanaged ReShade add-on {name}; check compatibility before installing."
            ));
        }
    }
    let sr = downloads::installer_runtime(paths, false, req.auto_download_missing)?;
    let nr = downloads::installer_runtime(paths, true, req.auto_download_missing)?;
    let real_dir = game_dir;
    let staging = tempfile::tempdir().map_err(|e| e.to_string())?;
    let game_dir = staging.path();
    let consumer = if is_32bit {
        game_dir.join("host64")
    } else {
        game_dir.to_owned()
    };
    let mut plan = WritePlan::default();
    plan.file(&sr, &consumer.join("nvngx_dlss.dll"))?;
    plan.file(&nr, &consumer.join("nvngx_dlssnr.dll"))?;

    // Each group is validated as a unit and refreshed once if anything is missing or stale.
    let mut package =
        |id: &str, repo: &str, files: &[(&str, PathBuf, &str)]| -> Result<(), String> {
            let root = paths.deps_cache_dir.join(id);
            let pins: Vec<_> = files.iter().map(|&(name, _, hash)| (name, hash)).collect();
            ensure_package(paths, id, repo, &pins, req.auto_download_missing, || {
                emit(2, "Downloading required package", id, "running");
            })?;
            for (name, dest, _) in files {
                plan.file(&root.join(name), dest)?;
            }
            Ok(())
        };

    let mut reshade = vec![("ReShade64.dll", consumer.join("dxgi.dll"), RESHADE64)];
    if is_32bit {
        reshade.push(("ReShade32.dll", game_dir.join(primary_proxy), RESHADE32));
    }
    let shaders = game_dir.join("reshade-shaders/Shaders");
    if needs_feeder {
        reshade.push((
            "Shaders/ReShade.fxh",
            shaders.join("ReShade.fxh"),
            RESHADE_HEADER,
        ));
    }
    if !direct_opti {
        package("reshade_addon", "crosire/reshade", &reshade)?;
    }
    if needs_feeder {
        let mut files = vec![(
            "reshade-shaders/Shaders/DLSS5_Feed.fx",
            shaders.join("DLSS5_Feed.fx"),
            FEED_SHADER,
        )];
        if is_32bit {
            files.push((
                "dlss5-feed.addon32",
                game_dir.join("dlss5-feed.addon32"),
                FEED32,
            ));
            files.push((
                "host64/dlss5-feed-host64.exe",
                consumer.join("dlss5-feed-host64.exe"),
                FEED_HOST,
            ));
        } else {
            files.push((
                "dlss5-feed.addon64",
                game_dir.join("dlss5-feed.addon64"),
                FEED64,
            ));
        }
        package("dlss5_feeder", "jlrouzies-fr/DLSS5-Feeder", &files)?;
    }
    if wants_renodx_only {
        package(
            "renodx",
            "RankFTW/rhi-repo",
            &[(
                "renodx-dlss5.addon64",
                game_dir.join("renodx-dlss5.addon64"),
                RENODX,
            )],
        )?;
    } else {
        let proxy = if is_32bit {
            "winmm.dll"
        } else {
            &secondary_proxy
        };
        let mut files = vec![("OptiScaler.dll", consumer.join(proxy), OPTISCALER)];
        files.extend(
            OPTI_SUPPORT
                .iter()
                .map(|&(file, digest)| (file, consumer.join(file), digest)),
        );
        package(
            "optiscaler",
            "jlrouzies-fr/OptiScaler-DLSSNR-PreSR-Multipass",
            &files,
        )?;
    }
    if wants_lumenite {
        let files: Vec<_> = LUMENITE
            .iter()
            .map(|&(file, digest)| (file, game_dir.join("reshade-shaders").join(file), digest))
            .collect();
        package("lumenite_fx", "umar-afzaal/LumeniteFX", &files)?;
    }
    if wants_d3d9_wrapper {
        let (file, digest) = if is_32bit {
            ("MS/x86/D3D9.dll", DGV_X86)
        } else {
            ("MS/x64/D3D9.dll", DGV_X64)
        };
        package(
            "dgvoodoo2",
            "dege-diosg/dgVoodoo2",
            &[(file, game_dir.join("d3d9.dll"), digest)],
        )?;
        plan.text(game_dir.join("dgVoodoo.conf"), dgvoodoo_conf().into())?;
    }
    emit(
        2,
        "Verified release files",
        "Required binaries match the architecture-specific release hashes.",
        "done",
    );
    emit(
        3,
        "Preparing restoration",
        "Checking managed files and original backups.",
        "running",
    );
    let backup_dir = paths.backups_dir.join(slugify(&req.game_id));
    let mut backed_up_files = prior
        .as_ref()
        .map(|m| m.backed_up_files.clone())
        .unwrap_or_default();
    for name in &backed_up_files {
        if !backup_dir.join(name).is_file() {
            return Err(format!("Missing original backup: {name}"));
        }
    }
    emit(
        3,
        "Preparing restoration",
        "Original backups checked.",
        "done",
    );
    emit(
        4,
        "Staged release packages",
        "Prepared a temporary installation outside the game directory.",
        "done",
    );

    if !direct_opti && !(shared_dxgi && real_dir.join("ReShade.ini").is_file()) {
        plan.text(
            game_dir.join("ReShade.ini"),
            build_reshade_ini(needs_feeder),
        )?;
    }
    if needs_feeder {
        plan.text(
            game_dir.join("ReShadePreset.ini"),
            build_reshade_preset_ini(wants_lumenite),
        )?;
    }
    if !wants_renodx_only {
        plan.text(
            consumer.join("OptiScaler.ini"),
            build_optiscaler_nr_ini(req),
        )?;
    }
    if is_32bit {
        plan.text(consumer.join("ReShade.ini"), build_reshade_ini(false))?;
    }

    let mut all_files = Vec::new();
    crate::deployment::collect(game_dir, Path::new(""), &mut all_files)
        .map_err(|e| e.to_string())?;
    let mut borrowed_files = Vec::new();
    for rel in &all_files {
        let name = rel.to_string_lossy().replace('\\', "/");
        let target = real_dir.join(rel);
        if rel.ancestors().any(|p| real_dir.join(p).is_symlink()) {
            return Err(format!("Linked destination: {}", target.display()));
        }
        if keep_existing && target.is_file() && !prior_staged_set.contains(&name.to_lowercase()) {
            if !same_contents(&game_dir.join(rel), &target).map_err(|e| e.to_string())? {
                return Err(format!("Replacement would change preserved file {name}. Keep the current setup or review a separate compatible recipe."));
            }
            fs::remove_file(game_dir.join(rel)).map_err(|e| e.to_string())?;
            borrowed_files.push(name);
            continue;
        }
        if !matches!(
            name.to_ascii_lowercase().as_str(),
            "nvngx_dlss.dll" | "nvngx_dlssnr.dll" | "reshadepreset.ini"
        ) && target.is_file()
            && !prior_staged_set.contains(&name.to_lowercase())
            && same_contents(&game_dir.join(rel), &target).map_err(|e| e.to_string())?
        {
            // Keep ownership with the original installer. No write, backup or uninstall operation.
            fs::remove_file(game_dir.join(rel)).map_err(|e| e.to_string())?;
            borrowed_files.push(name);
        }
    }
    let mut staged_rel_paths: Vec<String> = all_files
        .iter()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .collect();
    staged_rel_paths.retain(|name| !borrowed_files.contains(name));
    staged_rel_paths.sort();
    // Previous managed files must remain tracked when repairing an older recipe.
    let staged_labels = staged_rel_paths.clone();
    if let Some(m) = &prior {
        staged_rel_paths.extend(
            m.staged_relative_paths
                .iter()
                .filter(|p| !staged_labels.contains(p) && real_dir.join(p).is_file())
                .cloned(),
        );
    }
    let originals: Vec<_> = ["nvngx_dlss.dll", "nvngx_dlssnr.dll", "ReShadePreset.ini"]
        .into_iter()
        .filter(|p| {
            game_dir.join(p).is_file()
                && real_dir.join(p).is_file()
                && !prior_staged_set.contains(&p.to_lowercase())
        })
        .collect();
    if prior.is_some() && !originals.is_empty() {
        return Err("Repair would replace a newly introduced original. Preserve it and review the installation.".into());
    }
    backed_up_files.extend(originals.iter().map(|p| p.to_string()));
    let mut staged_dirs = prior
        .as_ref()
        .map(|m| m.staged_dirs.clone())
        .unwrap_or_default();
    for file in &staged_rel_paths {
        for parent in Path::new(file)
            .ancestors()
            .skip(1)
            .filter(|p| !p.as_os_str().is_empty())
        {
            if !real_dir.join(parent).exists() {
                staged_dirs.push(parent.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    staged_dirs.sort();
    staged_dirs.dedup();
    let manifest = StagedManifest {
        game_id: req.game_id.clone(),
        override_stack: req.override_stack.clone(),
        exe_architecture: pe.architecture.clone(),
        dlss_sr_version: req.selected_dlss_sr_version.clone(),
        dlss_neural_version: "310.9.16".into(),
        staged_files: staged_labels.clone(),
        staged_relative_paths: staged_rel_paths,
        borrowed_files,
        staged_dirs,
        backed_up_files: backed_up_files.clone(),
        backup_dir: backup_dir.to_string_lossy().to_string(),
    };
    let manifest_json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("Failed serializing manifest: {e}"))?;
    plan.text(game_dir.join(MANIFEST_FILE), manifest_json)?;

    emit(
        5,
        "Writing ReShade & Neural Rendering Configs",
        "Prepared the configuration files required by the selected route.",
        "done",
    );

    // STEP 6: Post-Install Disk Verification
    emit(
        6,
        "Verifying Installed Files on Disk",
        "Checking proxy DLL bitness, neural runtime presence, and shader compilation paths...",
        "running",
    );

    let mut transaction =
        crate::deployment::Deployment::prepare(&game_dir, &real_dir, &prior_staged_set)?;
    fs::create_dir_all(&paths.backups_dir).map_err(|e| e.to_string())?;
    let scratch = tempfile::tempdir_in(&paths.backups_dir).map_err(|e| e.to_string())?;
    let receipt_path = backup_dir.join(RECEIPT);
    let mut digests = std::collections::BTreeMap::new();
    for name in &backed_up_files {
        let backup = if prior.is_some() {
            backup_dir.join(name)
        } else {
            let file = scratch.path().join(name);
            fs::copy(real_dir.join(name), &file).map_err(|e| e.to_string())?;
            file
        };
        digests.insert(name.clone(), digest_file(&backup)?);
    }
    let mut binaries = std::collections::BTreeMap::new();
    for name in &manifest.staged_relative_paths {
        if name.to_ascii_lowercase().ends_with(".dll")
            || name.contains(".addon")
            || name.to_ascii_lowercase().ends_with(".exe")
        {
            let staged = game_dir.join(name);
            let file = if staged.exists() {
                staged
            } else {
                real_dir.join(name)
            };
            binaries.insert(name.clone(), digest_file(&file)?);
        }
    }
    let receipt = Receipt {
        game_dir: real_dir.canonicalize().map_err(|e| e.to_string())?,
        manifest_digest: digest_file(&game_dir.join(MANIFEST_FILE))?,
        originals: digests,
        binaries,
    };
    let pending = scratch.path().join(RECEIPT);
    let encoded = serde_json::to_vec(&receipt).map_err(|e| e.to_string())?;
    fs::write(&pending, &encoded).map_err(|e| e.to_string())?;
    let old_receipt = if prior.is_some() {
        Some(fs::read(&receipt_path).map_err(|e| e.to_string())?)
    } else {
        None
    };
    // An empty legacy backup folder is safe to replace; nonempty orphans were blocked at preflight.
    if prior.is_none() && backup_dir.exists() {
        fs::remove_dir(&backup_dir).map_err(|e| e.to_string())?;
    }
    transaction.apply()?;
    let publish = if prior.is_none() {
        fs::rename(scratch.path(), &backup_dir)
    } else {
        fs::rename(&pending, &receipt_path)
    };
    if let Err(e) = publish {
        transaction.rollback()?;
        return Err(format!("Unable to publish restoration records: {e}"));
    }
    let game_dir = real_dir;
    let inspection = inspect_game_dlss5_on_disk(
        paths,
        &req.game_id,
        &req.install_path,
        &req.executable,
        req.steam_app_id.as_deref(),
    );

    if inspection.install_status != "verified" {
        let err_msg = format!("Post-install verification failed: {}", inspection.summary);
        emit(6, "Verifying Installed Files on Disk", &err_msg, "error");
        transaction.rollback()?;
        if let Some(old) = old_receipt {
            fs::write(&receipt_path, old).map_err(|e| e.to_string())?;
        } else {
            fs::remove_dir_all(&backup_dir).map_err(|e| e.to_string())?;
        }
        return Err(err_msg);
    }

    let done_msg = format!(
        "Installed files ({}) in {}. Neural rendering has not been confirmed at runtime.",
        pe.architecture,
        game_dir.display()
    );
    emit(6, "Verifying Installed Files on Disk", &done_msg, "done");

    Ok(Dlss5OperationResult {
        success: true,
        installed_files: staged_labels,
        backed_up_files,
        backup_dir: backup_dir.to_string_lossy().to_string(),
        message: done_msg,
        inspection: Some(inspection),
    })
}

/// Completely removes every staged file & directory listed in `.ngx-inspector-manifest.json`
/// and restores every original backed-up file byte-for-byte back to the game directory.
pub fn uninstall_dlss5_from_game_dir(
    paths: &AppPaths,
    game_id: &str,
    install_path: &str,
) -> Result<Dlss5OperationResult, String> {
    let _guard = INSTALL_LOCK
        .lock()
        .map_err(|_| "Previous installer operation was interrupted")?;
    let game_dir = PathBuf::from(install_path);
    let _process_lock = external::operation_lock(paths, &game_dir)?;
    if !game_dir.exists() || !game_dir.is_dir() {
        return Err(format!(
            "Game executable folder does not exist on disk: {}",
            install_path
        ));
    }

    let backup_dir = paths.backups_dir.join(slugify(game_id));
    let manifest = restoration(paths, game_id, &game_dir)?;
    let restored_files = manifest.backed_up_files;
    let mut files = manifest.staged_relative_paths;
    files.extend(
        manifest
            .staged_files
            .iter()
            .map(|p| p.split(" (").next().unwrap_or(p).to_owned()),
    );
    files.sort();
    files.dedup();
    for rel in files.iter().chain(restored_files.iter()) {
        let path = Path::new(rel);
        if path
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
            || path.ancestors().any(|p| game_dir.join(p).is_symlink())
        {
            return Err(format!("Unsafe restoration path: {rel}"));
        }
    }
    for rel in &restored_files {
        if !backup_dir.join(rel).is_file() {
            return Err(format!("Missing original backup: {rel}"));
        }
    }
    // Move owned files aside on the target volume until every original is restored.
    let journal = tempfile::tempdir_in(&game_dir).map_err(|e| e.to_string())?;
    let mut moved = Vec::new();
    let mut replaced = Vec::new();
    files.push(MANIFEST_FILE.into());
    let apply = (|| -> io::Result<()> {
        for name in &files {
            let target = game_dir.join(name);
            if target.exists() {
                let saved = journal.path().join(name);
                fs::create_dir_all(saved.parent().unwrap())?;
                fs::rename(&target, saved)?;
                moved.push(name);
            }
        }
        for name in &restored_files {
            let target = game_dir.join(name);
            let tmp = tempfile::NamedTempFile::new_in(target.parent().unwrap())?;
            fs::copy(backup_dir.join(name), tmp.path())?;
            tmp.persist(&target)?;
            replaced.push(name);
        }
        Ok(())
    })();
    if let Err(error) = apply {
        let mut rollback_errors = Vec::new();
        for name in replaced {
            if let Err(e) = fs::remove_file(game_dir.join(name)) {
                rollback_errors.push(e.to_string());
            }
        }
        for name in moved.into_iter().rev() {
            if let Err(e) = fs::rename(journal.path().join(name), game_dir.join(name)) {
                rollback_errors.push(e.to_string());
            }
        }
        if !rollback_errors.is_empty() {
            return Err(format!(
                "Restore failed ({error}). Recovery journal at {}: {}",
                journal.keep().display(),
                rollback_errors.join(", ")
            ));
        }
        return Err(format!("Restore rolled back: {error}"));
    }
    for name in manifest.staged_dirs.iter().rev() {
        let _ = fs::remove_dir(game_dir.join(name));
    }
    for name in &restored_files {
        fs::remove_file(backup_dir.join(name)).map_err(|e| e.to_string())?;
    }
    fs::remove_file(backup_dir.join(RECEIPT)).map_err(|e| e.to_string())?;
    let _ = fs::remove_dir(&backup_dir);

    let post_inspect = inspect_game_dlss5_on_disk(paths, game_id, install_path, "", None);

    Ok(Dlss5OperationResult {
        success: true,
        installed_files: Vec::new(),
        backed_up_files: restored_files.clone(),
        backup_dir: backup_dir.to_string_lossy().to_string(),
        message: if restored_files.is_empty() {
            format!(
                "Removed all staged DLSS 5 files from {}.",
                game_dir.display()
            )
        } else {
            format!(
                "Removed staged DLSS 5 files and restored {} original backed-up file(s) in {}.",
                restored_files.len(),
                game_dir.display()
            )
        },
        inspection: Some(post_inspect),
    })
}

fn pick_secondary_proxy_dll(
    pe: &PeInspection,
    game_dir: &Path,
    prior_staged: &HashSet<String>,
) -> Option<String> {
    let candidates = [
        "winmm.dll",
        "version.dll",
        "dbghelp.dll",
        "winhttp.dll",
        "wininet.dll",
    ];
    // Prefer a DLL explicitly imported by the game executable that isn't already a foreign file in game_dir
    for cand in candidates {
        let imported = pe.imported_dlls.iter().any(|d| d == cand);
        let occupied = game_dir.join(cand).exists() && !prior_staged.contains(cand);
        if imported && !occupied {
            return Some(cand.to_string());
        }
    }
    None
}

fn ensure_package(
    paths: &AppPaths,
    id: &str,
    repo: &str,
    pins: &[(&str, &str)],
    download: bool,
    fetching: impl FnOnce(),
) -> Result<(), String> {
    let root = paths.deps_cache_dir.join(id);
    let validate = || {
        pins.iter()
            .try_for_each(|(name, digest)| verify_pinned(&root.join(name), digest))
    };
    match validate() {
        Ok(()) => Ok(()),
        Err(_) if download => {
            fetching();
            downloads::sync_and_download_github_repo(paths, id, repo, false)?;
            validate().map_err(|e| format!("{id}: {e}"))
        }
        Err(e) => Err(format!("{id}: {e}")),
    }
}

/// Warm the supported automatic recipes. No executable or game directory is accepted.
pub(crate) fn prepare_cache(
    paths: &AppPaths,
    mut progress: impl FnMut(&str),
) -> Result<(), String> {
    let _guard = INSTALL_LOCK.lock().map_err(|e| e.to_string())?;
    progress("1/7 · Checking DLSS SR 310.9.1");
    downloads::installer_runtime(paths, false, true)?;
    progress("2/7 · Checking DLSS NR 310.9.16");
    downloads::installer_runtime(paths, true, true)?;
    let mut opti = OPTI_SUPPORT.to_vec();
    opti.push(("OptiScaler.dll", OPTISCALER));
    let groups: &[(&str, &str, &str, &[(&str, &str)])] = &[
        (
            "3/7 · ReShade 6.8.0",
            "reshade_addon",
            "crosire/reshade",
            &[
                ("ReShade32.dll", RESHADE32),
                ("ReShade64.dll", RESHADE64),
                ("Shaders/ReShade.fxh", RESHADE_HEADER),
            ],
        ),
        (
            "4/7 · Feeder 2.0.0",
            "dlss5_feeder",
            "jlrouzies-fr/DLSS5-Feeder",
            &[
                ("dlss5-feed.addon32", FEED32),
                ("dlss5-feed.addon64", FEED64),
                ("host64/dlss5-feed-host64.exe", FEED_HOST),
                ("reshade-shaders/Shaders/DLSS5_Feed.fx", FEED_SHADER),
            ],
        ),
        (
            "5/7 · OptiScaler NR 0.8.93",
            "optiscaler",
            "jlrouzies-fr/OptiScaler-DLSSNR-PreSR-Multipass",
            &opti,
        ),
        (
            "6/7 · RenoDX 10.8.0",
            "renodx",
            "RankFTW/rhi-repo",
            &[("renodx-dlss5.addon64", RENODX)],
        ),
        (
            "7/7 · dgVoodoo 2.87.6",
            "dgvoodoo2",
            "dege-diosg/dgVoodoo2",
            &[("MS/x86/D3D9.dll", DGV_X86), ("MS/x64/D3D9.dll", DGV_X64)],
        ),
    ];
    for &(label, id, repo, pins) in groups {
        progress(&format!("Checking {label}"));
        ensure_package(paths, id, repo, pins, true, || {
            progress(&format!("Downloading {label}"))
        })?;
    }
    Ok(())
}

fn same_contents(left: &Path, right: &Path) -> io::Result<bool> {
    use io::Read;
    let mut a = fs::File::open(left)?;
    let mut b = fs::File::open(right)?;
    let mut remaining = a.metadata()?.len();
    if remaining != b.metadata()?.len() {
        return Ok(false);
    }
    let (mut x, mut y) = ([0u8; 16384], [0u8; 16384]);
    while remaining > 0 {
        let n = remaining.min(x.len() as u64) as usize;
        a.read_exact(&mut x[..n])?;
        b.read_exact(&mut y[..n])?;
        if x[..n] != y[..n] {
            return Ok(false);
        }
        remaining -= n as u64;
    }
    Ok(true)
}

// Key all destinations by Windows spelling before publishing anything to the game.
#[derive(Default)]
struct WritePlan(std::collections::BTreeMap<String, PathBuf>);
impl WritePlan {
    fn prior(&mut self, dest: &Path) -> Option<PathBuf> {
        let key = dest.to_string_lossy().replace('\\', "/").to_lowercase();
        if let Some(existing) = self.0.get(&key) {
            return Some(existing.clone());
        }
        self.0.insert(key, dest.to_owned());
        None
    }

    fn file(&mut self, src: &Path, dest: &Path) -> Result<(), String> {
        if let Some(previous) = self.prior(dest) {
            if same_contents(src, &previous).map_err(|e| e.to_string())? {
                return Ok(());
            }
            return Err(format!(
                "Conflicting package files target {}",
                dest.display()
            ));
        }
        fs::create_dir_all(dest.parent().ok_or("Invalid staging path")?)
            .and_then(|_| fs::copy(src, dest))
            .map_err(|e| format!("Cannot stage {}: {e}", dest.display()))?;
        Ok(())
    }

    fn text(&mut self, dest: PathBuf, content: String) -> Result<(), String> {
        if let Some(previous) = self.prior(&dest) {
            if fs::read(previous).map_err(|e| e.to_string())? == content.as_bytes() {
                return Ok(());
            }
            return Err(format!(
                "Conflicting configuration target {}",
                dest.display()
            ));
        }
        fs::write(dest, content).map_err(|e| e.to_string())
    }
}

fn build_reshade_ini(with_preset: bool) -> String {
    let preset_line = if with_preset {
        "PresetPath=.\\ReShadePreset.ini\n"
    } else {
        ""
    };
    format!(
        "[GENERAL]\nEffectSearchPaths=.\\reshade-shaders\\Shaders\\**\nTextureSearchPaths=.\\reshade-shaders\\Textures\\**\n{preset_line}PreprocessorDefinitions=RESHADE_DEPTH_LINEARIZATION_FAR_PLANE=1000.0,RESHADE_DEPTH_INPUT_IS_UPSIDE_DOWN=0,RESHADE_DEPTH_INPUT_IS_REVERSED=1,RESHADE_DEPTH_INPUT_IS_LOGARITHMIC=0\n\n[ADDON]\nAddonPath=.\\\n\n[INPUT]\nKeyOverlay=36,0,0,0\n"
    )
}

fn build_reshade_preset_ini(use_lumenite_kernel: bool) -> String {
    if use_lumenite_kernel {
        "Techniques=Lumenite_Kernel@lumenite_Kernel.fx,DLSS5_Feed@DLSS5_Feed.fx\nTechniqueSorting=Lumenite_Kernel@lumenite_Kernel.fx,DLSS5_Feed@DLSS5_Feed.fx\n\n[DLSS5_Feed.fx]\nPreprocessorDefinitions=DLSS5_MV_PROVIDER=3\n".to_string()
    } else {
        "Techniques=DLSS5_Feed@DLSS5_Feed.fx\n\n[DLSS5_Feed.fx]\nPreprocessorDefinitions=DLSS5_MV_PROVIDER=5\n".to_string()
    }
}

fn build_optiscaler_nr_ini(req: &InstallDlss5Request) -> String {
    let quality_ratio = match req.upscaler_mode.as_str() {
        "DLAA" => "1.0",
        "DLSS Quality" => "1.5",
        "DLSS Balanced" => "1.7",
        _ => "2.0",
    };
    format!(
        "; Generated by ngx-inspector v{}\n; Game: {}\n\n[DlssNr]\nEnabled=true\nWorkingScale={:.2}\n\n[DLSS]\nEnabled=true\nRenderPresetOverride=true\n\n[Upscalers]\nDx12Upscaler=dlss\nDx11Upscaler=dlss\nVulkanUpscaler=dlss\nOverrideMode={}\nQualityRatio={}\n\n[Log]\nLogToFile=true\nLogLevel=2\n\n[Spoofing]\nDxgi=false\nStreamlineSpoofing=false\n\n[Menu]\nOverlayMenu=true\nShortcutKey=45\n\n[DLSS5Neural]\nStack={}\nNeuralVersion={}\nNeuralModelScalePercent={}\nNexus222FrameGenMode={}\nNexus222Profile={}\n",
        env!("CARGO_PKG_VERSION"),
        req.game_title,
        f64::from(req.neural_model_scale.clamp(25, 200)) / 100.0,
        req.upscaler_mode,
        quality_ratio,
        req.override_stack,
        "310.9.16",
        req.neural_model_scale,
        req.nexus222_fg_mode,
        req.nexus222_perf_profile
    )
}

fn dgvoodoo_conf() -> &'static str {
    "[General]\nOutputAPI = d3d11_fl11_0\nFullScreenOutput = default\n\n[DirectX]\nVRAM = 2048\nFiltering = appdriven\ndgVoodooWatermark = false\nFastVideoMemoryAccess = true\n"
}

pub(crate) const RESHADE64: &str =
    "0cee63f9c9f13f3ac909c5b4903f4dbb4b719a7ab3b4f13b0deaf83c814b94f7";
pub(crate) const RESHADE32: &str =
    "da430e0a9c6eecefa0d1b27d05e16c426fb5d04e808b194d914eaac4b31bc0f8";
pub(crate) const RENODX: &str = "79871879324053d49931a9f8c1865fcb83e8146df4a56b146d7a8a14cc7e70fe";
pub(crate) const OPTISCALER: &str =
    "dcd43b2438539acc694ddade5821ae67a99b02cd24ade2f63053ece6edf37b2c";
pub(crate) const DGV_X86: &str = "060cb161eb7a0c608a520185f0b334db325ad71d69016bc26060c9d5b9651f7d";
pub(crate) const DGV_X64: &str = "4eea9c105fb43aab91a381dec88a42fa9dc62c283a76e222c74e5ccf4e4c956a";
pub(crate) const SR: &str = "3975567b8943c53acce397f2b72380092f84f162d00b0d2c7d08a1025c563983";
pub(crate) const NR: &str = "2bc19bc09a7b89dd44f73e2ac0108fcc586e2154bdd0830f242f4f040e28789f";

fn digest_file(path: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    let mut file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    use io::Read;
    let mut buffer = [0; 65536];
    loop {
        let count = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

pub(crate) fn verify_pinned(path: &Path, expected: &str) -> Result<(), String> {
    if digest_file(path)? != expected {
        return Err(format!(
            "{} does not match the required release. Refresh the dependency cache.",
            path.display()
        ));
    }
    Ok(())
}

const FEED_SHADER: &str = "72f537693374f5d2f63900cccb1cf48dd067dde3ef982c94086c8801448d5f6d";
const FEED32: &str = "7ec337e0023652655fbf0f40f815bc1b4cd95eec43e1216a681a9ac0bcef2793";
const FEED_HOST: &str = "7d360bf6d7b21d2d180346a40d74eafea45581802374225e6d30737fb97bc48f";
const FEED64: &str = "d2b940c7617f8bc418ee0b02d3aed28cfd58e44e6095f0f862b6ff96a4388ffa";
const OPTI_SUPPORT: &[(&str, &str)] = &[
    (
        "OptiScaler/amd_fidelityfx_framegeneration_dx12.dll",
        "02297beedd285e822d3a64f314cf00faf378dcec0edc47ff0c4dd71b3a8c2f18",
    ),
    (
        "OptiScaler/amd_fidelityfx_loader_dx12.dll",
        "e2d85aa05a9bd9ed8b38935fdf5199372cca6f74c12015143bb6f945ee1608aa",
    ),
    (
        "OptiScaler/amd_fidelityfx_upscaler_dx12.dll",
        "d0dcccc74a43c44ba435b7a369b456e0970d8a4464e4bd683119b374f2c9fb46",
    ),
    (
        "OptiScaler/amd_fidelityfx_vk.dll",
        "a1624cc4238fef046f30c4d80ce3f47be63fc5f5373f49e3ee9edb9960f54c78",
    ),
    (
        "OptiScaler/D3D12_OptiScaler/D3D12Core.dll",
        "07d286c306f8117321422affd9e6388c12d0fb4be1c7fc689d9e899324feeb24",
    ),
    (
        "OptiScaler/libxell.dll",
        "d2030dcd694fda8f2ec7e044b13e6db8f0b56d4ba9113a5efad334e3f3ded8c7",
    ),
    (
        "OptiScaler/libxess.dll",
        "251659dd84a3e84de67c886a4186e01f3eca49b00641906fe38bb6b807e5d5b7",
    ),
    (
        "OptiScaler/libxess_dx11.dll",
        "c7cfe86f0c9d94e4fb3696d3cd5035e2bbb6a8b1b0572f8b7395a4cdfd0c625e",
    ),
    (
        "OptiScaler/libxess_fg.dll",
        "ec5e0c65e075570c6ede72618bb666d0be0c2e10b2ea9762c0fe8cb8e375ab27",
    ),
];
const LUMENITE: &[(&str, &str)] = &[
    (
        "Shaders/include/lumenite_ColorManagement.fxh",
        "116d3c41cd48f7787a2ed87eefc65fb2d9083fc1ab609766a3fbcca3e62649a6",
    ),
    (
        "Shaders/include/lumenite_Compute.fxh",
        "736e3f39fc0c48a405c4d10b0d158502009db940e2673ff778e6b919d3c1a55f",
    ),
    (
        "Shaders/include/lumenite_Helpers.fxh",
        "8826d613944be27e14095982b20098fff6d45e91c7d4028473c2f5b784c80028",
    ),
    (
        "Shaders/include/lumenite_Projections.fxh",
        "709ec414649b74e573ca0f12a5ef25998d332238f7cab14a3d91053c8d388cab",
    ),
    (
        "Shaders/lumenite_Kernel.fx",
        "95fdd83c188d46daf106a365a3d4a7ed495c5ed8fb0fc4a61566be4e2c4ed657",
    ),
];
const RESHADE_HEADER: &str = "6dabfbbaf968c3871905d2ea17f96572ff7b1cec01310b5d0e5252b66b30174f";

fn find_first_exe_in_dir(dir: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            if let Some(ext) = p.extension().and_then(|s| s.to_str()) {
                if ext.eq_ignore_ascii_case("exe") {
                    return Some(p);
                }
            }
        }
    }
    None
}

use std::io;

#[cfg(test)]
mod tests {
    use super::*;

    fn make_mock_pe_bytes(machine: u16) -> Vec<u8> {
        let mut buf = vec![0u8; 512];
        buf[0] = b'M';
        buf[1] = b'Z';
        let pe_off: u32 = 0x80;
        buf[0x3C..0x40].copy_from_slice(&pe_off.to_le_bytes());
        let p = pe_off as usize;
        buf[p..p + 4].copy_from_slice(b"PE\0\0");
        buf[p + 4..p + 6].copy_from_slice(&machine.to_le_bytes());
        buf[p + 20..p + 22].copy_from_slice(&240u16.to_le_bytes());
        let magic: u16 = if machine == 0x014C { 0x010B } else { 0x020B };
        buf[p + 24..p + 26].copy_from_slice(&magic.to_le_bytes());
        buf
    }

    fn setup_test_paths(tag: &str) -> (PathBuf, AppPaths) {
        let tmp = std::env::temp_dir().join(format!("ngx_test_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);

        let data_dir = tmp.join("portable_data");
        let cache_dir = data_dir.join("cache");
        let dlss_cache_dir = cache_dir.join("dlss");
        let deps_cache_dir = cache_dir.join("deps");
        let profiles_dir = data_dir.join("profiles");
        let backups_dir = data_dir.join("backups");
        let tools_dir = data_dir.join("tools");
        let state_file = data_dir.join("ngx_state.json");

        for d in [
            &data_dir,
            &cache_dir,
            &dlss_cache_dir,
            &deps_cache_dir,
            &profiles_dir,
            &backups_dir,
            &tools_dir,
        ] {
            fs::create_dir_all(d).unwrap();
        }

        (
            tmp,
            AppPaths {
                is_portable: true,
                data_dir,
                cache_dir,
                dlss_cache_dir,
                deps_cache_dir,
                profiles_dir,
                backups_dir,
                tools_dir,
                state_file,
            },
        )
    }

    fn game_fixture(
        tag: &str,
        machine: u16,
        api_import: &str,
        stack: &str,
    ) -> (PathBuf, AppPaths, InstallDlss5Request) {
        let (tmp, paths) = setup_test_paths(tag);
        let game = tmp.join("game");
        fs::create_dir(&game).unwrap();
        let mut exe = make_mock_pe_bytes(machine);
        exe.resize(1024, 0);
        exe[0x86..0x88].copy_from_slice(&1u16.to_le_bytes());
        let optional = 0x98;
        let import = optional + if machine == 0x8664 { 120 } else { 104 };
        exe[import..import + 4].copy_from_slice(&0x1000u32.to_le_bytes());
        exe[import - 12..import - 8].copy_from_slice(&16u32.to_le_bytes());
        exe[import + 4..import + 8].copy_from_slice(&60u32.to_le_bytes());
        let section = optional + 240;
        for (offset, value) in [(8, 512u32), (12, 0x1000), (16, 512), (20, 512)] {
            exe[section + offset..section + offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        for (i, dll) in [api_import, "winmm.dll"].iter().enumerate() {
            let name = 100 + i * 64;
            let descriptor = 512 + i * 20 + 12;
            exe[descriptor..descriptor + 4].copy_from_slice(&(0x1000 + name as u32).to_le_bytes());
            exe[512 + name..512 + name + dll.len()].copy_from_slice(dll.as_bytes());
        }
        fs::write(game.join("game.exe"), exe).unwrap();
        let req = InstallDlss5Request {
            is_multiplayer: false,
            steam_app_id: None,
            game_id: tag.into(),
            game_title: tag.into(),
            install_path: game.to_string_lossy().into(),
            executable: "game.exe".into(),
            api: String::new(),
            override_stack: stack.into(),
            selected_dlss_sr_version: "310.9.1.0".into(),
            selected_dlss_neural_version: "310.9.16".into(),
            upscaler_mode: "Quality".into(),
            neural_model_scale: 85,
            nexus222_fg_mode: "off".into(),
            nexus222_perf_profile: String::new(),
            auto_download_missing: false,
        };
        (tmp, paths, req)
    }

    fn bioshock_fixture(game: &Path, req: &mut InstallDlss5Request) {
        // PE32 layout from the reported Steam build. Functions are imported by name.
        let mut exe = fs::read(game.join("game.exe")).unwrap();
        fs::remove_file(game.join("game.exe")).unwrap();
        exe[512..].fill(0);
        fn put(data: &mut [u8], at: usize, value: u32) {
            data[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        for (i, (dll, symbol)) in [
            ("d3d9.dll", "Direct3DCreate9"),
            ("d3d11.dll", "D3D11CreateDevice"),
            ("dxgi.dll", "CreateDXGIFactory1"),
        ]
        .iter()
        .enumerate()
        {
            let delayed = i == 2;
            let descriptor = if delayed { 512 + 64 } else { 512 + i * 20 };
            let base = 144 + i * 80;
            if delayed {
                put(&mut exe, descriptor, 1);
            }
            put(
                &mut exe,
                descriptor + if delayed { 4 } else { 12 },
                0x1000 + base as u32,
            );
            put(
                &mut exe,
                descriptor + if delayed { 16 } else { 0 },
                0x1000 + base as u32 + 16,
            );
            put(
                &mut exe,
                descriptor + if delayed { 12 } else { 16 },
                0x1000 + base as u32 + 16,
            );
            put(&mut exe, 512 + base + 16, 0x1000 + base as u32 + 32);
            exe[512 + base..512 + base + dll.len()].copy_from_slice(dll.as_bytes());
            exe[512 + base + 34..512 + base + 34 + symbol.len()].copy_from_slice(symbol.as_bytes());
        }
        let delay_directory = 0x98 + 96 + 13 * 8;
        put(&mut exe, delay_directory, 0x1040);
        put(&mut exe, delay_directory + 4, 64);
        req.executable = "BioshockHD.exe".into();
        req.steam_app_id = Some("409710".into());
        req.api = "DX12".into();
        req.override_stack = "auto".into();
        req.selected_dlss_neural_version = "stale".into();
        fs::write(game.join(&req.executable), exe).unwrap();
    }

    #[test]
    fn mixed_renderer_exception_requires_complete_bioshock_signature() {
        let (tmp, _, mut req) = game_fixture("bioshock-imports", 0x014c, "d3d9.dll", "auto");
        let game = PathBuf::from(&req.install_path);
        bioshock_fixture(&game, &mut req);
        let path = game.join(&req.executable);
        let pe = inspect_pe_executable(&path);
        assert_eq!(pe.profile_imports, [true; 3]);
        assert_eq!(
            infer_api_from_pe_and_dir(&pe, &game, &req.executable, Some("409710")).as_deref(),
            Some("DX11")
        );
        assert!(infer_api_from_pe_and_dir(&pe, &game, &req.executable, Some("409711")).is_none());
        assert!(infer_api_from_pe_and_dir(&pe, &game, "other.exe", Some("409710")).is_none());
        let mut bytes = fs::read(&path).unwrap();
        bytes[0x98 + 96 + 13 * 8 + 4..0x98 + 96 + 13 * 8 + 8]
            .copy_from_slice(&u32::MAX.to_le_bytes());
        fs::write(&path, bytes).unwrap();
        let truncated = inspect_pe_executable(&path);
        assert!(
            infer_api_from_pe_and_dir(&truncated, &game, &req.executable, Some("409710")).is_none()
        );
        fs::remove_dir_all(tmp).unwrap();
    }

    #[test]
    fn plan_compares_windows_destinations_before_deployment() {
        let root = tempfile::tempdir().unwrap();
        let a = root.path().join("source.dll");
        fs::write(&a, b"release").unwrap();
        let mut plan = WritePlan::default();
        let dest = root.path().join("host64/OptiScaler/test.dll");
        plan.file(&a, &dest).unwrap();
        let alias = root.path().join("HOST64/optiscaler/TEST.DLL");
        plan.file(&a, &alias).unwrap();
        assert_eq!(plan.0.len(), 1);
        assert!(plan.text(alias, "different".into()).is_err());
        assert_eq!(fs::read(dest).unwrap(), b"release");
    }

    #[test]
    fn empty_cache_aborts_before_writing_game() {
        let (tmp, paths, req) =
            game_fixture("empty-cache", 0x014c, "d3d9.dll", "dxvk_dlss5_feeder");
        assert!(install_dlss5_to_game_dir(&paths, &req)
            .unwrap_err()
            .contains("nvngx_dlss.dll"));
        assert_eq!(fs::read_dir(&req.install_path).unwrap().count(), 1);
        fs::remove_dir_all(tmp).unwrap();
    }

    #[test]
    fn unmanaged_wrapper_and_protected_titles_are_blocked_before_downloads() {
        let (tmp, paths, mut req) =
            game_fixture("existing-wrapper", 0x014c, "d3d9.dll", "dxvk_dlss5_feeder");
        let game = Path::new(&req.install_path);
        fs::write(game.join("d3d9.dll"), b"foreign").unwrap();
        assert!(install_dlss5_to_game_dir(&paths, &req)
            .unwrap_err()
            .contains("unmanaged d3d9.dll"));
        assert_eq!(fs::read(game.join("d3d9.dll")).unwrap(), b"foreign");
        req.is_multiplayer = true;
        assert!(install_dlss5_to_game_dir(&paths, &req)
            .unwrap_err()
            .contains("Protected game"));
        assert!(!game.join(MANIFEST_FILE).exists());
        fs::remove_dir_all(tmp).unwrap();
    }

    #[test]
    fn dlss_and_dxgi_do_not_identify_dx12() {
        let (tmp, _, req) = game_fixture("unknown-api", 0x8664, "dxgi.dll", "renodx");
        let dir = Path::new(&req.install_path);
        fs::write(dir.join("nvngx_dlss.dll"), b"present").unwrap();
        let pe = inspect_pe_executable(&dir.join("game.exe"));
        assert_eq!(infer_api_from_pe_and_dir(&pe, dir, "game.exe", None), None);
        fs::remove_dir_all(tmp).unwrap();
    }

    #[test]
    fn vulkan_and_dxvk_are_recognized_without_deployment() {
        for (tag, import) in [("Vulkan", "vulkan-1.dll"), ("DXVK", "d3d11.dll")] {
            let (tmp, paths, req) = game_fixture(tag, 0x8664, import, "auto");
            let game = Path::new(&req.install_path);
            if tag == "DXVK" {
                fs::write(game.join("dxvk.conf"), b"").unwrap();
                fs::write(game.join("d3d11.dll"), b"existing").unwrap();
            }
            let inspection = inspect_game_dlss5_on_disk(
                &paths,
                &req.game_id,
                &req.install_path,
                &req.executable,
                None,
            );
            assert_eq!(inspection.detected_api, tag);
            assert!(inspection.automatic_stack.is_none());
            assert!(install_dlss5_to_game_dir(&paths, &req)
                .unwrap_err()
                .contains(tag));
            assert!(!game.join(MANIFEST_FILE).exists());
            fs::remove_dir_all(tmp).unwrap();
        }
    }

    #[test]
    fn incompatible_expert_pair_stops_before_cache_or_game_writes() {
        let (tmp, paths, mut req) =
            game_fixture("expert-versions", 0x8664, "d3d11.dll", "dlss5_dx11_bridge");
        for (sr, nr) in [("310.9.16", "310.9.16"), ("310.9.1", "5.2.0")] {
            req.selected_dlss_sr_version = sr.into();
            req.selected_dlss_neural_version = nr.into();
            assert!(install_dlss5_to_game_dir(&paths, &req)
                .unwrap_err()
                .contains("compatible runtimes"));
        }
        assert_eq!(fs::read_dir(&req.install_path).unwrap().count(), 1);
        fs::remove_dir_all(tmp).unwrap();
    }

    #[test]
    fn external_stacks_and_foreign_manifests_cannot_authorize_writes() {
        for stack in ["renodx", "optiscaler_native", "dlss5_dx11_bridge"] {
            let (tmp, paths, req) = game_fixture(stack, 0x8664, "d3d12.dll", "auto");
            let dir = Path::new(&req.install_path);
            for name in ["dxgi.dll", "nvngx_dlssnr.dll", "nvngx_dlss.dll"] {
                fs::write(dir.join(name), b"external").unwrap();
            }
            match stack {
                "renodx" => fs::write(dir.join("renodx-dlss5.addon64"), b"mod").unwrap(),
                "optiscaler_native" => {
                    fs::write(dir.join("winmm.dll"), b"external").unwrap();
                    fs::write(dir.join("OptiScaler.ini"), "[DlssNr]").unwrap();
                }
                _ => {
                    for name in ["dlss5-feed.addon64", "DLSS5_Feed.fx", "winmm.dll"] {
                        fs::write(dir.join(name), b"external").unwrap();
                    }
                }
            }
            for status in ["external_detected", "recovery_blocked"] {
                if status == "recovery_blocked" {
                    fs::write(dir.join(MANIFEST_FILE), "{broken").unwrap();
                }
                let disk = inspect_game_dlss5_on_disk(
                    &paths,
                    &req.game_id,
                    &req.install_path,
                    &req.executable,
                    None,
                );
                assert_eq!(disk.install_status, status);
                assert!(!disk.original_state_backed_up);
                assert!(install_dlss5_to_game_dir(&paths, &req).is_err());
                assert!(
                    uninstall_dlss5_from_game_dir(&paths, &req.game_id, &req.install_path).is_err()
                );
                assert_eq!(fs::read(dir.join("dxgi.dll")).unwrap(), b"external");
            }
            fs::remove_dir_all(tmp).unwrap();
        }
    }

    fn archived_addon_roundtrip(paths: &AppPaths, template: &InstallDlss5Request, asset: &Path) {
        let temp = tempfile::tempdir().unwrap();
        for (id, title, exe, sub) in [
            (
                "3489700",
                "Stellar Blade",
                "SB-Win64-Shipping.exe",
                "SB/Binaries/Win64",
            ),
            ("3280350", "Death Stranding 2", "DS2.exe", ""),
        ] {
            let apps = temp.path().join("steamapps");
            let dir = apps.join("common").join(title).join(sub);
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                apps.join(format!("appmanifest_{id}.acf")),
                format!("\"appid\" \"{id}\"\n\"installdir\" \"{title}\""),
            )
            .unwrap();
            let (tmp, _, _) = game_fixture(
                title,
                0x8664,
                if id == "3489700" {
                    "dxgi.dll"
                } else {
                    "d3d12.dll"
                },
                "auto",
            );
            fs::copy(tmp.join("game/game.exe"), dir.join(exe)).unwrap();
            fs::remove_dir_all(tmp).unwrap();
            let mut req = template.clone();
            req.game_id = id.into();
            req.steam_app_id = Some(id.into());
            req.install_path = dir.display().to_string();
            req.executable = exe.into();
            for n in [
                "nvngx_dlss.dll",
                "nvngx_dlssnr.dll",
                "ReShade.ini",
                "dxgi.dll",
            ] {
                fs::write(dir.join(n), b"preserved").unwrap();
            }
            let addon = dir.join("renodx-dlss5.addon64");
            let mut bytes = fs::read(asset).unwrap();
            if id == "3280350" {
                bytes.extend_from_slice(b"test-only unknown build");
            }
            fs::write(&addon, &bytes).unwrap();
            let disk = inspect_game_dlss5_on_disk(paths, id, &req.install_path, exe, Some(id));
            assert_eq!(disk.detected_api, "DX12");
            assert!(disk.installed);
            let preview = external::preview(paths, &req).unwrap();
            let item = &preview.items[0];
            assert_eq!(item.path, "renodx-dlss5.addon64");
            assert_eq!(item.change.starts_with("Review candidate"), id == "3280350");
            for action in ["addon", "remove"] {
                external::change(paths, &req, action, std::slice::from_ref(item)).unwrap();
                if action == "remove" {
                    assert!(!addon.exists());
                } else {
                    assert!(verify_pinned(&addon, RENODX).is_ok());
                }
                external::change(paths, &req, "undo", &[]).unwrap();
                assert_eq!(fs::read(&addon).unwrap(), bytes);
            }
            for n in [
                "nvngx_dlss.dll",
                "nvngx_dlssnr.dll",
                "ReShade.ini",
                "dxgi.dll",
            ] {
                assert_eq!(fs::read(dir.join(n)).unwrap(), b"preserved");
            }
        }
    }

    fn external_intake_roundtrip(paths: &AppPaths, req: &InstallDlss5Request, game: &Path) {
        let rename = "renodx-dlss5.addon64";
        let cache = |id: &str, name: &str| paths.deps_cache_dir.join(id).join(name);
        let addon = game.join(rename);
        let shared = game.join("ReShade.ini");
        let custom = b"[ADDON]\r\nAddonPath=.\\\r\n[INPUT]\r\nKeyOverlay=99\r\n";
        fs::copy(cache("renodx", rename), &addon).unwrap();
        fs::copy(
            cache("reshade_addon", "ReShade64.dll"),
            game.join("dxgi.dll"),
        )
        .unwrap();
        fs::write(&shared, custom).unwrap();
        let preset = game.join("ReShadePreset.ini");
        let settings =
            b"Techniques=Custom@Custom.fx,DLSS5_Feed@DLSS5_Feed.fx\r\n[Custom.fx]\r\nColor=1\r\n";
        fs::write(&preset, settings).unwrap();
        fs::copy(
            cache("dlss5_feeder", "dlss5-feed.addon64"),
            game.join("dlss5-feed.addon64"),
        )
        .unwrap();
        fs::copy(
            cache("optiscaler", "OptiScaler.dll"),
            game.join("winmm.dll"),
        )
        .unwrap();
        fs::write(
            game.join("OptiScaler.ini"),
            "[DlssNr]\r\nEnabled=true\r\n[Other]\r\nCustom=yes\r\n",
        )
        .unwrap();
        fs::write(game.join("other-shader.fx"), b"other").unwrap();
        let p = external::preview(paths, req).unwrap();
        assert_eq!(p.items.len(), 5);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let hold = fs::OpenOptions::new()
                .read(true)
                .share_mode(1)
                .open(&addon)
                .unwrap();
            assert!(external::change(paths, req, "remove", &p.items).is_err());
            drop(hold);
            assert_eq!(fs::read(&preset).unwrap(), settings);
            assert!(game.join("dlss5-feed.addon64").is_file());
        }
        external::change(paths, req, "remove", &p.items).unwrap();
        assert!(!addon.exists());
        assert!(!game.join("winmm.dll").exists());
        assert_eq!(
            fs::read_to_string(game.join("OptiScaler.ini")).unwrap(),
            "[DlssNr]\r\nEnabled=false\r\n[Other]\r\nCustom=yes\r\n"
        );
        assert_eq!(
            fs::read(&preset).unwrap(),
            b"Techniques=Custom@Custom.fx\r\n[Custom.fx]\r\nColor=1\r\n"
        );
        assert_eq!(fs::read(game.join("nvngx_dlss.dll")).unwrap(), b"original");
        let record = paths
            .data_dir
            .join("external-backups")
            .join(format!("{}.json", slugify(&req.game_id)));
        let original_record = fs::read(&record).unwrap();
        let mut altered: serde_json::Value = serde_json::from_slice(&original_record).unwrap();
        altered["items"][0]["path"] = "nvngx_dlss.dll".into();
        fs::write(&record, serde_json::to_vec(&altered).unwrap()).unwrap();
        assert!(external::change(paths, req, "undo", &[]).is_err());
        assert_eq!(fs::read(game.join("nvngx_dlss.dll")).unwrap(), b"original");
        fs::write(&record, original_record).unwrap();
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let hold = fs::OpenOptions::new()
                .read(true)
                .share_mode(1)
                .open(&preset)
                .unwrap();
            assert!(external::change(paths, req, "undo", &[]).is_err());
            assert!(fs::read_to_string(game.join("OptiScaler.ini"))
                .unwrap()
                .contains("Enabled=false"));
            drop(hold);
        }
        fs::write(&addon, b"later file").unwrap();
        assert!(external::change(paths, req, "undo", &[]).is_err());
        assert_eq!(fs::read(&addon).unwrap(), b"later file");
        fs::remove_file(&addon).unwrap();
        external::change(paths, req, "undo", &[]).unwrap();
        assert_eq!(fs::read(&preset).unwrap(), settings);
        assert_eq!(fs::read(&shared).unwrap(), custom);
        for name in ["OptiScaler.ini", "winmm.dll", "dlss5-feed.addon64"] {
            fs::remove_file(game.join(name)).unwrap();
        }
        let items = external::preview(paths, req).unwrap().items;
        assert_eq!(items.len(), 1);
        let error = external::change(paths, req, "replace", &items).unwrap_err();
        assert!(error.contains("rolled back"), "{error}");
        assert!(addon.is_file());
        assert_eq!(fs::read(game.join("nvngx_dlss.dll")).unwrap(), b"original");
        fs::copy(
            downloads::installer_runtime(paths, false, false).unwrap(),
            game.join("nvngx_dlss.dll"),
        )
        .unwrap();
        external::change(paths, req, "replace", &items).unwrap();
        assert!(game.join(MANIFEST_FILE).is_file());
        assert!(external::change(paths, req, "undo", &[]).is_err());
        uninstall_dlss5_from_game_dir(paths, &req.game_id, &req.install_path).unwrap();
        external::change(paths, req, "undo", &[]).unwrap();
        assert!(verify_pinned(&addon, RENODX).is_ok());
        assert!(verify_pinned(&game.join("dxgi.dll"), RESHADE64).is_ok());
        assert!(verify_pinned(&game.join("nvngx_dlss.dll"), SR).is_ok());
        assert_eq!(fs::read(&shared).unwrap(), custom);
        assert_eq!(fs::read(game.join("other-shader.fx")).unwrap(), b"other");
        for name in [
            rename,
            "ReShade.ini",
            "ReShadePreset.ini",
            "other-shader.fx",
            "dxgi.dll",
        ] {
            fs::remove_file(game.join(name)).unwrap();
        }
        fs::write(game.join("nvngx_dlss.dll"), b"original").unwrap();
    }

    #[test]
    #[ignore = "Downloads pinned Windows release packages, or uses NGX_TEST_CACHE"]
    fn installer_release_packages_install_repair_and_restore() {
        let clean_cache = tempfile::tempdir().unwrap();
        for (tag, arch, api, stack) in [
            ("dx12-native", 0x8664, "d3d12.dll", "renodx"),
            ("cyberpunk-steam", 0x8664, "dxgi.dll", "auto"),
            ("dx12-opti", 0x8664, "d3d12.dll", "optiscaler_native"),
            (
                "bioshock-style-dx11",
                0x014c,
                "d3d11.dll",
                "dlss5_dx11_bridge",
            ),
            ("legacy-dx10", 0x8664, "d3d10.dll", "dlss5_dx11_bridge"),
            ("opengl-x86", 0x014c, "opengl32.dll", "dlss5_dx11_bridge"),
            (
                "lumenite-dx11",
                0x8664,
                "d3d11.dll",
                "dlss5_feeder_lumenite",
            ),
            ("legacy-dx9", 0x014c, "d3d9.dll", "dxvk_dlss5_feeder"),
        ] {
            let (tmp, mut paths, mut req) = game_fixture(tag, arch, api, stack);
            if let Some(cache) = std::env::var_os("NGX_TEST_CACHE") {
                paths.deps_cache_dir = PathBuf::from(&cache).join("deps");
                paths.dlss_cache_dir = PathBuf::from(cache).join("dlss");
            } else {
                req.auto_download_missing = true;
                paths.deps_cache_dir = clean_cache.path().join("deps");
                paths.dlss_cache_dir = clean_cache.path().join("dlss");
            }
            if tag == "legacy-dx9" {
                let steam = tmp.join("Steam/steamapps");
                let bin = steam.join("common/Bioshock/Builds/Release");
                fs::create_dir_all(&bin).unwrap();
                let mut bytes = fs::read(Path::new(&req.install_path).join("game.exe")).unwrap();
                let i = bytes.windows(9).position(|w| w == b"winmm.dll").unwrap();
                bytes[i..i + 9].copy_from_slice(b"d3d10.dll");
                fs::write(bin.join("Bioshock.exe"), bytes).unwrap();
                req.install_path = bin.to_str().unwrap().into();
                req.executable = "Bioshock.exe".into();
                req.steam_app_id = Some("7670".into());
                let pe = inspect_pe_executable(&bin.join("Bioshock.exe"));
                assert!(
                    infer_api_from_pe_and_dir(&pe, &bin, &req.executable, Some("7670")).is_none()
                );
                fs::write(
                    steam.join("appmanifest_7670.acf"),
                    "\"appid\" \"7670\"\n\"installdir\" \"Bioshock\"",
                )
                .unwrap();
                assert!(classic_bioshock(&pe, &bin, &req.executable, Some("7670")));
            }
            if tag == "cyberpunk-steam" {
                let steamapps = tmp.join("SteamLibrary/steamapps");
                let bin = steamapps.join("common/Cyberpunk 2077/bin/x64");
                fs::create_dir_all(&bin).unwrap();
                let exe = bin.join("Cyberpunk2077.exe");
                fs::rename(Path::new(&req.install_path).join("game.exe"), &exe).unwrap();
                req.install_path = bin.to_str().unwrap().into();
                req.executable = "Cyberpunk2077.exe".into();
                req.steam_app_id = Some("1091500".into());
                let pe = inspect_pe_executable(&exe);
                fs::write(bin.join("nvngx_dlss.dll"), b"original").unwrap();
                assert!(
                    infer_api_from_pe_and_dir(&pe, &bin, &req.executable, Some("1091500"))
                        .is_none()
                );
                fs::write(
                    steamapps.join("appmanifest_1091500.acf"),
                    r#""appid" "1091500"
"installdir" "Cyberpunk 2077""#,
                )
                .unwrap();
                assert!(infer_api_from_pe_and_dir(&pe, &bin, &req.executable, Some("1")).is_none());
                assert_eq!(
                    infer_api_from_pe_and_dir(&pe, &bin, &req.executable, None).as_deref(),
                    Some("DX12")
                );
            }
            let game_path = PathBuf::from(&req.install_path);
            let game = game_path.as_path();
            let support_name = "OptiScaler/amd_fidelityfx_framegeneration_dx12.dll";
            let external = game.join("host64").join(support_name);
            if tag == "bioshock-style-dx11" {
                bioshock_fixture(game, &mut req);
                if req.auto_download_missing {
                    let mut updates = Vec::new();
                    prepare_cache(&paths, |message| updates.push(message.to_owned())).unwrap();
                    assert!(updates.iter().any(|m| m.contains("7/7")));
                    assert_eq!(fs::read_dir(game).unwrap().count(), 1);
                    req.auto_download_missing = false;
                }
                fs::create_dir_all(external.parent().unwrap()).unwrap();
                fs::write(&external, b"original third-party file").unwrap();
                let inspect = inspect_game_dlss5_on_disk(
                    &paths,
                    &req.game_id,
                    &req.install_path,
                    &req.executable,
                    req.steam_app_id.as_deref(),
                );
                assert_eq!(inspect.install_status, "not_installed");
                let error = install_dlss5_to_game_dir(&paths, &req).unwrap_err();
                assert!(error.contains("back up the file"), "{error}");
                assert_eq!(fs::read(&external).unwrap(), b"original third-party file");
                assert!(!game.join(MANIFEST_FILE).exists());
                assert!(!game.join("dxgi.dll").exists());
                fs::copy(
                    paths.deps_cache_dir.join("optiscaler").join(support_name),
                    &external,
                )
                .unwrap();
            }
            if tag == "dx12-native" || tag == "legacy-dx9" {
                req.override_stack = "auto".into();
            }
            if arch == 0x8664 {
                fs::write(game.join("nvngx_dlss.dll"), b"original").unwrap();
            }
            let installed = install_dlss5_to_game_dir(&paths, &req).unwrap();
            assert!(installed.success);
            if tag == "cyberpunk-steam" {
                assert_eq!(
                    installed
                        .inspection
                        .as_ref()
                        .unwrap()
                        .automatic_stack
                        .as_deref(),
                    Some("renodx")
                );
                assert!(!game.join("dbghelp.dll").exists());
                assert!(game.join("dxgi.dll").is_file());
            }
            if tag == "bioshock-style-dx11" {
                let inspection = installed.inspection.as_ref().unwrap();
                assert_eq!(inspection.detected_api, "DX11");
                assert_eq!(inspection.proxy_dll_name, "dxgi.dll");
                assert_eq!(
                    inspect_pe_executable(&game.join("dxgi.dll")).architecture,
                    "x86"
                );
                assert!(!game.join("d3d9.dll").exists());
                assert!(!game.join("dgVoodoo.conf").exists());
            }
            if tag == "bioshock-style-dx11" {
                let backup = paths.backups_dir.join(slugify(&req.game_id));
                let record = backup.join(RECEIPT);
                let receipt = fs::read(&record).unwrap();
                let manifest = fs::read(game.join(MANIFEST_FILE)).unwrap();
                let mut old: serde_json::Value =
                    serde_json::from_str(include_str!("../tests/fixtures/bioshock-07881e0.json"))
                        .unwrap();
                old["backupDir"] = backup.to_string_lossy().into_owned().into();
                fs::write(game.join(MANIFEST_FILE), serde_json::to_vec(&old).unwrap()).unwrap();
                fs::remove_file(&record).unwrap();
                let disk = inspect_game_dlss5_on_disk(
                    &paths,
                    &req.game_id,
                    &req.install_path,
                    &req.executable,
                    Some("409710"),
                );
                assert!(
                    disk.installed
                        && !disk.original_state_backed_up
                        && disk.missing_files.is_empty()
                );
                let preview = external::preview(&paths, &req).unwrap();
                assert!(preview.legacy);
                let addon = preview
                    .items
                    .into_iter()
                    .find(|i| i.path == "dlss5-feed.addon32")
                    .unwrap();
                external::change(&paths, &req, "addon", std::slice::from_ref(&addon)).unwrap();
                external::change(&paths, &req, "undo", &[]).unwrap();
                external::change(&paths, &req, "remove", &[addon]).unwrap();
                assert!(!game.join("dlss5-feed.addon32").exists());
                external::change(&paths, &req, "undo", &[]).unwrap();
                fs::write(game.join(MANIFEST_FILE), manifest).unwrap();
                fs::write(record, receipt).unwrap();
            }
            if arch == 0x014c {
                assert!(fs::read_to_string(game.join("host64/OptiScaler.ini"))
                    .unwrap()
                    .contains("WorkingScale=0.85"));
                assert!(game.join("host64/dlss5-feed-host64.exe").is_file());
                assert!(fs::read_to_string(game.join("ReShadePreset.ini"))
                    .unwrap()
                    .contains("DLSS5_MV_PROVIDER=5"));
            }
            if stack == "dlss5_feeder_lumenite" {
                assert!(fs::read_to_string(game.join("ReShadePreset.ini"))
                    .unwrap()
                    .contains("DLSS5_MV_PROVIDER=3"));
            }
            if api == "d3d9.dll" {
                assert!(game.join("d3d9.dll").is_file());
            }
            let hook = if tag == "dx12-native" || tag == "dx12-opti" {
                "winmm.dll"
            } else if tag == "cyberpunk-steam" {
                "dxgi.dll"
            } else if api == "opengl32.dll" {
                "opengl32.dll"
            } else {
                "dxgi.dll"
            };
            if tag == "cyberpunk-steam" {
                let backup = paths.backups_dir.join(slugify(&req.game_id));
                let check_blocked = || {
                    let disk = inspect_game_dlss5_on_disk(
                        &paths,
                        &req.game_id,
                        &req.install_path,
                        &req.executable,
                        Some("1091500"),
                    );
                    assert_eq!(disk.install_status, "recovery_blocked");
                    assert!(!disk.original_state_backed_up);
                    assert!(install_dlss5_to_game_dir(&paths, &req).is_err());
                    assert!(
                        uninstall_dlss5_from_game_dir(&paths, &req.game_id, &req.install_path)
                            .is_err()
                    );
                    assert!(game.join(hook).exists());
                };
                let manifest = fs::read(game.join(MANIFEST_FILE)).unwrap();
                fs::remove_file(game.join(MANIFEST_FILE)).unwrap();
                check_blocked();
                fs::write(game.join(MANIFEST_FILE), b"{}").unwrap();
                check_blocked();
                fs::write(game.join(MANIFEST_FILE), manifest).unwrap();
                fs::write(backup.join("nvngx_dlss.dll"), b"incorrect backup").unwrap();
                check_blocked();
                fs::write(backup.join("nvngx_dlss.dll"), b"original").unwrap();
                assert!(
                    uninstall_dlss5_from_game_dir(&paths, "different-game", &req.install_path)
                        .is_err()
                );
            }
            fs::remove_file(game.join(hook)).unwrap();
            install_dlss5_to_game_dir(&paths, &req).unwrap();
            assert!(game.join(hook).is_file());
            uninstall_dlss5_from_game_dir(&paths, &req.game_id, &req.install_path).unwrap();
            if arch == 0x8664 {
                assert_eq!(fs::read(game.join("nvngx_dlss.dll")).unwrap(), b"original");
            }
            assert!(!game.join(hook).exists());
            if tag == "bioshock-style-dx11" {
                assert!(same_contents(
                    &external,
                    &paths.deps_cache_dir.join("optiscaler").join(support_name)
                )
                .unwrap());
                assert!(!game.join("host64/winmm.dll").exists());
            } else {
                assert!(!game.join("host64").exists());
            }
            if tag == "cyberpunk-steam" && paths.deps_cache_dir.starts_with(clean_cache.path()) {
                prepare_cache(&paths, |_| {}).unwrap();
                if let Some(asset) = std::env::var_os("NGX_PARITY_RENODX") {
                    archived_addon_roundtrip(&paths, &req, Path::new(&asset));
                }
                external_intake_roundtrip(&paths, &req, game);
                let collateral = game.join("OptiScaler/amd_fidelityfx_framegeneration_dx12.dll");
                fs::create_dir_all(collateral.parent().unwrap()).unwrap();
                fs::write(&collateral, b"foreign support file").unwrap();
                let fallback = install_dlss5_to_game_dir(&paths, &req).unwrap();
                assert_eq!(
                    fallback.inspection.unwrap().automatic_stack.as_deref(),
                    Some("renodx")
                );
                uninstall_dlss5_from_game_dir(&paths, &req.game_id, &req.install_path).unwrap();
                assert_eq!(fs::read(&collateral).unwrap(), b"foreign support file");
                fs::remove_file(collateral).unwrap();
                let occupied = game.join("dbghelp.dll");
                fs::write(&occupied, b"unknown debugging library").unwrap();
                let disk = inspect_game_dlss5_on_disk(
                    &paths,
                    &req.game_id,
                    &req.install_path,
                    &req.executable,
                    Some("1091500"),
                );
                assert_eq!(disk.install_status, "not_installed");
                assert!(disk.automatic_stack.is_none());
                assert!(disk.present_files.iter().any(|p| p == "dbghelp.dll"));
                assert!(install_dlss5_to_game_dir(&paths, &req).is_err());
                assert_eq!(fs::read(&occupied).unwrap(), b"unknown debugging library");
                #[cfg(windows)]
                {
                    let system = system_dbghelp().unwrap();
                    if let Some(sdk) = std::env::var_os("NGX_TEST_MICROSOFT_DEBUGGER") {
                        fs::copy(&sdk, &occupied).unwrap();
                        assert!(
                            signed_debug_library(&occupied),
                            "Could not verify signed Microsoft debugger fixture"
                        );
                        assert!(!same_contents(&system, &occupied).unwrap());
                        let result = install_dlss5_to_game_dir(&paths, &req).unwrap();
                        assert_eq!(
                            result.inspection.unwrap().automatic_stack.as_deref(),
                            Some("renodx")
                        );
                        uninstall_dlss5_from_game_dir(&paths, &req.game_id, &req.install_path)
                            .unwrap();
                        assert!(same_contents(Path::new(&sdk), &occupied).unwrap());
                    }
                    if let Some(sdk) = std::env::var_os("ProgramFiles(x86)")
                        .map(PathBuf::from)
                        .map(|p| p.join("Windows Kits/10/Debuggers/x64/dbghelp.dll"))
                        .filter(|p| p.is_file())
                    {
                        fs::copy(&sdk, &occupied).unwrap();
                        assert!(
                            signed_debug_library(&occupied),
                            "Could not verify Microsoft Windows SDK dbghelp"
                        );
                    }
                    fs::copy(&system, &occupied).unwrap();
                    let exe = game.join(&req.executable);
                    let original = fs::read(&exe).unwrap();
                    let mut no_routes = original.clone();
                    for name in [b"dxgi.dll".as_slice(), b"winmm.dll".as_slice()] {
                        let i = no_routes
                            .windows(name.len())
                            .position(|w| w == name)
                            .unwrap();
                        no_routes[i] = b'q';
                    }
                    fs::write(&exe, no_routes).unwrap();
                    assert!(install_dlss5_to_game_dir(&paths, &req).is_err());
                    fs::write(&exe, original).unwrap();
                    let fallback = install_dlss5_to_game_dir(&paths, &req).unwrap();
                    assert_eq!(
                        fallback.inspection.unwrap().automatic_stack.as_deref(),
                        Some("renodx")
                    );
                    assert!(same_contents(&system, &occupied).unwrap());
                    uninstall_dlss5_from_game_dir(&paths, &req.game_id, &req.install_path).unwrap();
                    assert!(same_contents(&system, &occupied).unwrap());
                }
                fs::remove_file(occupied).unwrap();
                // Only mutate the test-owned cache. Prime the fallback as an online user would.
                prepare_cache(&paths, |_| {}).unwrap();
                fs::remove_file(paths.deps_cache_dir.join("optiscaler/OptiScaler.dll")).unwrap();
                req.auto_download_missing = false;
                let exe = game.join(&req.executable);
                let original_pe = fs::read(&exe).unwrap();
                let mut dynamic = original_pe.clone();
                let offset = dynamic.windows(8).position(|w| w == b"dxgi.dll").unwrap();
                dynamic[offset..offset + 8].copy_from_slice(b"test.dll");
                fs::write(&exe, dynamic).unwrap();
                let failure = install_dlss5_to_game_dir(&paths, &req).unwrap_err();
                assert!(failure.contains("DXGI import"), "{failure}");
                assert!(!game.join(MANIFEST_FILE).exists());
                fs::write(&exe, original_pe).unwrap();
                let fallback = install_dlss5_to_game_dir(&paths, &req).unwrap();
                assert_eq!(
                    fallback.inspection.unwrap().automatic_stack.as_deref(),
                    Some("renodx")
                );
                assert!(game.join("renodx-dlss5.addon64").exists());
                uninstall_dlss5_from_game_dir(&paths, &req.game_id, &req.install_path).unwrap();
                fs::remove_file(paths.deps_cache_dir.join("renodx/renodx-dlss5.addon64")).unwrap();
                assert!(install_dlss5_to_game_dir(&paths, &req).is_err());
                assert_eq!(fs::read(game.join("nvngx_dlss.dll")).unwrap(), b"original");
                assert!(!game.join("dxgi.dll").exists());
            }
            if api == "d3d9.dll" && paths.deps_cache_dir.starts_with(clean_cache.path()) {
                req.auto_download_missing = false;
                let wrapper = paths.deps_cache_dir.join("dgvoodoo2/MS/x86/D3D9.dll");
                fs::remove_file(&wrapper).unwrap();
                assert!(install_dlss5_to_game_dir(&paths, &req)
                    .unwrap_err()
                    .contains("dgvoodoo2"));
                fs::write(&wrapper, make_mock_pe_bytes(0x8664)).unwrap();
                assert!(install_dlss5_to_game_dir(&paths, &req)
                    .unwrap_err()
                    .contains("required release"));
                assert_eq!(fs::read_dir(game).unwrap().count(), 1);
                let host = paths
                    .deps_cache_dir
                    .join("dlss5_feeder/host64/dlss5-feed-host64.exe");
                fs::write(host, make_mock_pe_bytes(0x8664)).unwrap();
                assert!(install_dlss5_to_game_dir(&paths, &req)
                    .unwrap_err()
                    .contains("dlss5_feeder"));
                assert_eq!(fs::read_dir(game).unwrap().count(), 1);
            }
            fs::remove_dir_all(tmp).unwrap();
        }
    }

    #[test]
    fn detects_pre_existing_external_dlss5_installation_without_manifest() {
        let (tmp, paths) = setup_test_paths("external_detect");
        let game_dir = tmp.join("AlanWake2");
        fs::create_dir_all(&game_dir).unwrap();
        fs::write(game_dir.join("AlanWake2.exe"), make_mock_pe_bytes(0x8664)).unwrap();
        fs::write(game_dir.join("dxgi.dll"), make_mock_pe_bytes(0x8664)).unwrap();
        fs::write(game_dir.join("renodx-dlss5.addon64"), b"EXT_RENODX").unwrap();
        fs::write(game_dir.join("nvngx_dlssnr.dll"), b"EXT_DLSSNR").unwrap();
        fs::write(game_dir.join("nvngx_dlss.dll"), b"EXT_DLSS").unwrap();

        let check = inspect_game_dlss5_on_disk(
            &paths,
            "game_alan_wake_2",
            &game_dir.to_string_lossy(),
            "AlanWake2.exe",
            None,
        );
        assert!(check.installed);
        assert_eq!(check.install_status, "external_detected");

        assert!(!check.original_state_backed_up);
        assert!(uninstall_dlss5_from_game_dir(
            &paths,
            "game_alan_wake_2",
            &game_dir.to_string_lossy()
        )
        .is_err());
        assert!(game_dir.join("renodx-dlss5.addon64").exists());
        let _ = fs::remove_dir_all(&tmp);
    }
}
