use crate::downloads;
use crate::models::{
    DetectedDlssVersions, Dlss5DiskInspection, Dlss5InstallProgressEvent, Dlss5OperationResult,
    DlssSwapResult, InstallDlss5Request,
};
use crate::scanner::slugify;
use crate::storage::{find_file_named_recursive, is_dependency_dir_ready, is_executable_running, AppPaths};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MANIFEST_FILE: &str = ".ngx-inspector-manifest.json";

const RUNTIME_LOG_CANDIDATES: &[&str] = &[
    "ReShade.log",
    "dxgi.log",
    "opengl32.log",
    "d3d11.log",
    "d3d9.log",
    "OptiScaler.log",
    "dlss5-feed.log",
    "dlss5-feeder.log",
    "host64/ReShade.log",
    "host64/dxgi.log",
    "host64/OptiScaler.log",
    "host64/dlss5-feed.log",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct StagedFileRecord {
    sha256: String,
    size_bytes: u64,
}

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
    staged_dirs: Vec<String>,
    backed_up_files: Vec<String>,
    backup_dir: String,
    #[serde(default)]
    installed_at_epoch_ms: u64,
    #[serde(default)]
    last_launched_at_epoch_ms: u64,
    #[serde(default)]
    pre_install_log_mtimes: HashMap<String, u64>,
    #[serde(default)]
    file_hashes: HashMap<String, StagedFileRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DlssSwapBackupMeta {
    game_dir: String,
    entries: HashMap<String, String>, // backup_leaf -> relative_path_in_game_dir
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn file_mtime_ms(path: &Path) -> Option<u64> {
    fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
}

fn collect_log_mtimes(game_dir: &Path) -> HashMap<String, u64> {
    let mut out = HashMap::new();
    for &rel in RUNTIME_LOG_CANDIDATES {
        let p = game_dir.join(rel);
        if p.is_file() {
            if let Some(ms) = file_mtime_ms(&p) {
                out.insert(rel.to_string(), ms);
            }
        }
    }
    out
}

fn is_hash_tracked_artifact(rel_path: &str) -> bool {
    let lower = rel_path.to_ascii_lowercase();
    lower.ends_with(".dll")
        || lower.ends_with(".addon64")
        || lower.ends_with(".addon32")
        || lower.ends_with(".exe")
        || lower.ends_with(".fx")
        || lower.ends_with(".fxh")
}

pub fn compute_file_sha256_hex(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65_536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        let _ = write!(&mut out, "{b:02x}");
    }
    Ok(out)
}

/// Records the latest game launch timestamp inside `.ngx-inspector-manifest.json`
/// only when a manifest already exists (never writes into unmodified game folders).
pub fn record_game_launch_in_manifest(game_dir: &Path) {
    let manifest_path = game_dir.join(MANIFEST_FILE);
    if !manifest_path.is_file() {
        return;
    }
    let Ok(raw) = fs::read_to_string(&manifest_path) else {
        return;
    };
    let Ok(mut manifest) = serde_json::from_str::<StagedManifest>(&raw) else {
        return;
    };
    manifest.last_launched_at_epoch_ms = now_epoch_ms();
    if let Ok(updated) = serde_json::to_string_pretty(&manifest) {
        let _ = fs::write(&manifest_path, updated);
    }
}

#[derive(Debug, Clone)]
pub struct RuntimeLogVerification {
    pub mod_loaded_status: String,
    pub mod_loaded_detail: Option<String>,
    pub neural_verified_status: String,
    pub neural_verified_detail: Option<String>,
}

pub fn verify_runtime_logs_summary(game_dir: &Path) -> RuntimeLogVerification {
    let manifest: Option<StagedManifest> = fs::read_to_string(game_dir.join(MANIFEST_FILE))
        .ok()
        .and_then(|raw| serde_json::from_str::<StagedManifest>(&raw).ok());
    verify_runtime_logs_in_game_dir(game_dir, "dxgi.dll", manifest.as_ref())
}

fn read_tail_lossy(path: &Path, max_bytes: usize) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let start = len.saturating_sub(max_bytes as u64);
    if start > 0 {
        file.seek(SeekFrom::Start(start)).ok()?;
    }
    let mut buf = Vec::with_capacity((len - start) as usize);
    file.read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

fn is_benign_error_zero_line(lower_line: &str) -> bool {
    lower_line.contains("0 errors")
        || lower_line.contains("0 error")
        || lower_line.contains("no errors")
        || lower_line.contains("errors: 0")
        || lower_line.contains("error_code=0")
        || lower_line.contains("error=0")
        || lower_line.contains("error: none")
}

fn verify_runtime_logs_in_game_dir(
    game_dir: &Path,
    proxy_dll_name: &str,
    manifest: Option<&StagedManifest>,
) -> RuntimeLogVerification {
    let proxy_mtime = file_mtime_ms(&game_dir.join(proxy_dll_name)).unwrap_or(0);
    let baseline_ms = manifest
        .map(|m| {
            m.installed_at_epoch_ms
                .max(m.last_launched_at_epoch_ms.saturating_sub(2_000))
        })
        .unwrap_or(proxy_mtime);

    let mut saw_any_log = false;
    let mut saw_stale_log = false;
    let mut loaded_source: Option<String> = None;
    let mut load_error_source: Option<String> = None;
    let mut neural_source: Option<String> = None;
    let mut neural_error_source: Option<String> = None;

    for &rel in RUNTIME_LOG_CANDIDATES {
        let log_path = game_dir.join(rel);
        if !log_path.is_file() {
            continue;
        }
        saw_any_log = true;
        let Some(mtime_ms) = file_mtime_ms(&log_path) else {
            continue;
        };

        let unchanged_since_pre_install = manifest
            .and_then(|m| m.pre_install_log_mtimes.get(rel).copied())
            .map(|pre_ms| mtime_ms <= pre_ms)
            .unwrap_or(false);

        if unchanged_since_pre_install || (baseline_ms > 0 && mtime_ms < baseline_ms) {
            saw_stale_log = true;
            continue;
        }

        let Some(content) = read_tail_lossy(&log_path, 262_144) else {
            continue;
        };
        let lower = content.to_ascii_lowercase();

        let reshade_loaded = lower.contains("reshade")
            && (lower.contains("initialized")
                || lower.contains("compiling")
                || lower.contains("successfully loaded")
                || lower.contains("loaded addon")
                || lower.contains("registering"));
        let optiscaler_loaded = lower.contains("optiscaler")
            && (lower.contains("init") || lower.contains("loaded") || lower.contains("dlss"));
        let feeder_loaded = (lower.contains("dlss5-feed") || lower.contains("dlss5_feed"))
            && (lower.contains("init")
                || lower.contains("connected")
                || lower.contains("ready")
                || lower.contains("loaded"));

        if loaded_source.is_none() && (reshade_loaded || optiscaler_loaded || feeder_loaded) {
            loaded_source = Some(format!("Confirmed in {rel} (last launch)"));
        } else if load_error_source.is_none()
            && (lower.contains("failed to initialize reshade")
                || lower.contains("fatal hook error"))
        {
            load_error_source = Some(format!("Hook initialization error in {rel}"));
        }

        for line in lower.lines() {
            let mentions_neural = line.contains("nvngx_dlssnr")
                || line.contains("dlss5_feed.fx")
                || line.contains("dlss5-feed-host64")
                || line.contains("renodx-dlss5")
                || line.contains("[dlssnr]")
                || line.contains("neural rendering initialized")
                || line.contains("dlssnr: enabled");

            if !mentions_neural {
                continue;
            }

            let has_error_token = line.contains("fail")
                || (line.contains("error") && !is_benign_error_zero_line(line))
                || line.contains("missing")
                || line.contains("not found")
                || line.contains("unable to");

            if has_error_token {
                if neural_error_source.is_none() {
                    neural_error_source =
                        Some(format!("Neural pipeline error reported in {rel}"));
                }
            } else if neural_source.is_none() {
                neural_source =
                    Some(format!("Confirmed neural pipeline in {rel} (last launch)"));
            }
        }
    }

    let (mod_loaded_status, mod_loaded_detail) = if let Some(src) = loaded_source {
        ("loaded".to_string(), Some(src))
    } else if let Some(err) = load_error_source {
        ("error".to_string(), Some(err))
    } else if saw_stale_log {
        (
            "not_verified".to_string(),
            Some("Existing log is from an older session".to_string()),
        )
    } else if saw_any_log {
        (
            "not_verified".to_string(),
            Some("Log found, but hook initialization was not confirmed".to_string()),
        )
    } else {
        (
            "not_verified".to_string(),
            Some("No runtime log from last launch".to_string()),
        )
    };

    // Prioritize errors before marking verified so failing neural pipelines aren't hidden.
    let (neural_verified_status, neural_verified_detail) =
        if let Some(err) = neural_error_source {
            ("error".to_string(), Some(err))
        } else if mod_loaded_status == "loaded" && neural_source.is_some() {
            ("verified".to_string(), neural_source)
        } else if mod_loaded_status == "loaded" {
            (
                "not_verified".to_string(),
                Some("Mod loaded, but neural pipeline log proof was not found".to_string()),
            )
        } else if saw_stale_log {
            (
                "not_verified".to_string(),
                Some("Existing log is from an older session".to_string()),
            )
        } else {
            (
                "not_verified".to_string(),
                Some("No verified neural log from last launch".to_string()),
            )
        };

    RuntimeLogVerification {
        mod_loaded_status,
        mod_loaded_detail,
        neural_verified_status,
        neural_verified_detail,
    }
}

fn compare_manifest_drift(
    game_dir: &Path,
    manifest: &StagedManifest,
) -> (Vec<String>, Vec<String>) {
    let mut missing = Vec::new();
    let mut changed = Vec::new();
    let mut checked = HashSet::new();

    for rel in &manifest.staged_relative_paths {
        let norm = rel.replace('\\', "/");
        if !checked.insert(norm.to_ascii_lowercase()) {
            continue;
        }
        let target = game_dir.join(&norm);
        if !target.is_file() {
            missing.push(norm);
            continue;
        }
        let expected_opt = manifest.file_hashes.get(&norm).or_else(|| {
            manifest
                .file_hashes
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(&norm))
                .map(|(_, v)| v)
        });
        if let Some(expected) = expected_opt {
            // Fast path: reject obvious size changes before reading and hashing full file.
            if let Ok(meta) = fs::metadata(&target) {
                if meta.len() != expected.size_bytes {
                    changed.push(norm);
                    continue;
                }
            }
            if let Ok(actual_sha) = compute_file_sha256_hex(&target) {
                if !actual_sha.eq_ignore_ascii_case(&expected.sha256) {
                    changed.push(norm);
                }
            }
        }
    }

    (missing, changed)
}

#[derive(Debug, Clone)]
pub struct PeInspection {
    /// "x64" or "x86"
    pub architecture: String,
    pub is_valid_pe: bool,
    pub imported_dlls: Vec<String>,
}

fn read_exact_at(file: &mut File, offset: u64, len: usize) -> Option<Vec<u8>> {
    file.seek(SeekFrom::Start(offset)).ok()?;
    let mut buf = vec![0u8; len];
    file.read_exact(&mut buf).ok()?;
    Some(buf)
}

fn read_up_to_at(file: &mut File, offset: u64, max_len: usize) -> Option<Vec<u8>> {
    let file_len = file.metadata().ok()?.len();
    if offset >= file_len {
        return None;
    }
    let want = ((file_len - offset).min(max_len as u64)) as usize;
    read_exact_at(file, offset, want)
}

fn read_u16_le(buf: &[u8], off: usize) -> Option<u16> {
    buf.get(off..off + 2).map(|s| u16::from_le_bytes([s[0], s[1]]))
}

fn read_u32_le(buf: &[u8], off: usize) -> Option<u32> {
    buf.get(off..off + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

struct ParsedPeTables {
    architecture: String,
    sections: Vec<(u32, u32, u32, u32)>,
    import_rva: Option<u32>,
    resource_rva: Option<u32>,
}

fn parse_pe_tables(file: &mut File, fallback_arch: &str) -> Option<ParsedPeTables> {
    let file_len = file.metadata().ok()?.len();
    if file_len < 0x100 {
        return None;
    }
    let dos = read_exact_at(file, 0, 64)?;
    if dos[0] != 0x4D || dos[1] != 0x5A {
        return None;
    }
    let pe_offset = read_u32_le(&dos, 0x3C)? as u64;
    if pe_offset + 24 > file_len {
        return None;
    }
    let coff = read_exact_at(file, pe_offset, 24)?;
    if &coff[0..4] != b"PE\0\0" {
        return None;
    }
    let machine = read_u16_le(&coff, 4)?;
    let num_sections = (read_u16_le(&coff, 6)? as usize).min(96);
    let opt_header_size = read_u16_le(&coff, 20)? as usize;

    let architecture = match machine {
        0x014C => "x86".to_string(),
        0x8664 | 0xAA64 => "x64".to_string(),
        _ => fallback_arch.to_string(),
    };

    let opt_offset = pe_offset + 24;
    if opt_header_size < 96 || opt_offset + (opt_header_size as u64) > file_len {
        return Some(ParsedPeTables {
            architecture,
            sections: Vec::new(),
            import_rva: None,
            resource_rva: None,
        });
    }

    let opt = read_exact_at(file, opt_offset, opt_header_size)?;
    let magic = read_u16_le(&opt, 0)?;
    let dd_base = match magic {
        0x020B => 112usize, // PE32+ DataDirectory[0]
        0x010B => 96usize,  // PE32 DataDirectory[0]
        _ => {
            return Some(ParsedPeTables {
                architecture,
                sections: Vec::new(),
                import_rva: None,
                resource_rva: None,
            })
        }
    };

    let import_rva = read_u32_le(&opt, dd_base + 8).filter(|&r| r > 0);
    let resource_rva = read_u32_le(&opt, dd_base + 16).filter(|&r| r > 0);

    let sections_offset = opt_offset + (opt_header_size as u64);
    let sec_bytes_len = (num_sections * 40).min((file_len.saturating_sub(sections_offset)) as usize);
    let sec_buf = read_exact_at(file, sections_offset, sec_bytes_len).unwrap_or_default();
    let mut sections = Vec::with_capacity(num_sections);
    for chunk in sec_buf.chunks_exact(40) {
        let virt_size = read_u32_le(chunk, 8).unwrap_or(0);
        let virt_addr = read_u32_le(chunk, 12).unwrap_or(0);
        let raw_size = read_u32_le(chunk, 16).unwrap_or(0);
        let raw_ptr = read_u32_le(chunk, 20).unwrap_or(0);
        sections.push((virt_addr, virt_size.max(raw_size), raw_ptr, raw_size));
    }

    Some(ParsedPeTables {
        architecture,
        sections,
        import_rva,
        resource_rva,
    })
}

fn rva_to_file_offset(sections: &[(u32, u32, u32, u32)], file_len: u64, rva: u32) -> Option<u64> {
    if rva == 0 {
        return None;
    }
    for &(va, vsize, rptr, rsize) in sections {
        if rva >= va && rva < va.saturating_add(vsize) {
            let delta = rva - va;
            if delta < rsize {
                let off = (rptr as u64).saturating_add(delta as u64);
                if off < file_len {
                    return Some(off);
                }
            }
        }
    }
    None
}

/// Seek-based pure-Rust Windows PE header & Import Directory inspector.
/// Reads only PE headers and the Import Directory instead of loading multi-hundred-MB binaries.
pub fn inspect_pe_executable(exe_path: &Path) -> PeInspection {
    let fallback_arch = infer_arch_from_folder(exe_path.parent().unwrap_or_else(|| Path::new(".")));
    let Ok(mut file) = File::open(exe_path) else {
        return PeInspection {
            architecture: fallback_arch,
            is_valid_pe: false,
            imported_dlls: Vec::new(),
        };
    };

    let Some(tables) = parse_pe_tables(&mut file, &fallback_arch) else {
        return PeInspection {
            architecture: fallback_arch,
            is_valid_pe: false,
            imported_dlls: Vec::new(),
        };
    };

    let file_len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let mut imported_dlls = Vec::new();
    let mut seen = HashSet::new();

    if let Some(import_rva) = tables.import_rva {
        if let Some(desc_start) = rva_to_file_offset(&tables.sections, file_len, import_rva) {
            if let Some(desc_buf) = read_up_to_at(&mut file, desc_start, 256 * 20) {
                for chunk in desc_buf.chunks_exact(20) {
                    let name_rva = read_u32_le(chunk, 12).unwrap_or(0);
                    let first_thunk = read_u32_le(chunk, 16).unwrap_or(0);
                    if name_rva == 0 && first_thunk == 0 {
                        break;
                    }
                    if let Some(name_off) =
                        rva_to_file_offset(&tables.sections, file_len, name_rva)
                    {
                        if let Some(name_bytes) = read_up_to_at(&mut file, name_off, 128) {
                            let end = name_bytes
                                .iter()
                                .position(|&b| b == 0)
                                .unwrap_or(name_bytes.len());
                            if let Ok(dll_str) = std::str::from_utf8(&name_bytes[..end]) {
                                let lower = dll_str.trim().to_lowercase();
                                if lower.ends_with(".dll") && seen.insert(lower.clone()) {
                                    imported_dlls.push(lower);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    PeInspection {
        architecture: tables.architecture,
        is_valid_pe: true,
        imported_dlls,
    }
}

/// Extracts the exact Win32 `VS_FIXEDFILEINFO` FileVersion (`major.minor.patch.build`)
/// directly from a PE `.dll` or `.exe` resource section (`RT_VERSION = 16`).
pub fn read_pe_file_version(pe_path: &Path) -> Option<String> {
    let mut file = File::open(pe_path).ok()?;
    let tables = parse_pe_tables(&mut file, "x64")?;
    let res_rva = tables.resource_rva?;
    let file_len = file.metadata().ok()?.len();
    let res_root = rva_to_file_offset(&tables.sections, file_len, res_rva)?;

    // Level 1: Find RT_VERSION (type ID = 16) directory entry
    let level2_rva = find_resource_subdir_or_leaf(&mut file, res_root, 0, Some(16))?;
    // Level 2: First version resource name/ID
    let level3_rva = find_resource_subdir_or_leaf(&mut file, res_root, level2_rva, None)?;
    // Level 3: First language leaf data entry
    let data_entry_offset = find_resource_data_leaf(&mut file, res_root, level3_rva)?;

    let entry_buf = read_exact_at(&mut file, res_root + (data_entry_offset as u64), 16)?;
    let data_rva = read_u32_le(&entry_buf, 0)?;
    let data_size = (read_u32_le(&entry_buf, 4)? as usize).min(65_536);
    if data_size < 52 {
        return None;
    }

    let data_off = rva_to_file_offset(&tables.sections, file_len, data_rva)?;
    let version_bytes = read_up_to_at(&mut file, data_off, data_size)?;

    // Scan aligned/unaligned offsets for VS_FIXEDFILEINFO dwSignature (0xFEEF04BD)
    let sig = 0xFEEF_04BDu32.to_le_bytes();
    for pos in version_bytes.windows(4).enumerate().filter_map(|(i, w)| {
        if w == sig {
            Some(i)
        } else {
            None
        }
    }) {
        if pos + 52 > version_bytes.len() {
            continue;
        }
        let ver_ms = read_u32_le(&version_bytes, pos + 8)?;
        let ver_ls = read_u32_le(&version_bytes, pos + 12)?;
        let major = ver_ms >> 16;
        let minor = ver_ms & 0xFFFF;
        let patch = ver_ls >> 16;
        let build = ver_ls & 0xFFFF;
        if major > 0 || minor > 0 || patch > 0 {
            return Some(format!("{major}.{minor}.{patch}.{build}"));
        }
    }
    None
}

fn find_resource_subdir_or_leaf(
    file: &mut File,
    res_root: u64,
    dir_rel: u32,
    wanted_id: Option<u32>,
) -> Option<u32> {
    let hdr = read_exact_at(file, res_root + (dir_rel as u64), 16)?;
    let named_count = read_u16_le(&hdr, 12)? as usize;
    let id_count = read_u16_le(&hdr, 14)? as usize;
    let total = (named_count + id_count).min(128);
    let entries = read_up_to_at(file, res_root + (dir_rel as u64) + 16, total * 8)?;

    for idx in 0..total {
        let off = idx * 8;
        let name_or_id = read_u32_le(&entries, off)?;
        let child_off = read_u32_le(&entries, off + 4)?;
        let is_match = match wanted_id {
            Some(id) => (name_or_id & 0x8000_0000) == 0 && name_or_id == id,
            None => true,
        };
        if is_match && (child_off & 0x8000_0000) != 0 {
            return Some(child_off & 0x7FFF_FFFF);
        }
    }
    None
}

fn find_resource_data_leaf(file: &mut File, res_root: u64, dir_rel: u32) -> Option<u32> {
    let hdr = read_exact_at(file, res_root + (dir_rel as u64), 16)?;
    let named_count = read_u16_le(&hdr, 12)? as usize;
    let id_count = read_u16_le(&hdr, 14)? as usize;
    let total = (named_count + id_count).min(64);
    let entries = read_up_to_at(file, res_root + (dir_rel as u64) + 16, total * 8)?;

    for idx in 0..total {
        let off = idx * 8;
        let child_off = read_u32_le(&entries, off + 4)?;
        if (child_off & 0x8000_0000) == 0 {
            return Some(child_off);
        }
    }
    None
}

/// Detects standalone DLSS Super Resolution / Frame Gen / Ray Reconstruction DLLs inside a game directory.
pub fn detect_game_dlss_versions(
    paths: &AppPaths,
    game_id: &str,
    game_dir: &Path,
) -> DetectedDlssVersions {
    let sr_file = find_file_named_recursive(game_dir, "nvngx_dlss.dll", 3);
    let fg_file = find_file_named_recursive(game_dir, "nvngx_dlssg.dll", 3);
    let rr_file = find_file_named_recursive(game_dir, "nvngx_dlssd.dll", 3);
    detect_game_dlss_versions_from_paths(paths, game_id, game_dir, sr_file.as_deref(), fg_file.as_deref(), rr_file.as_deref())
}

pub fn detect_game_dlss_versions_from_paths(
    paths: &AppPaths,
    game_id: &str,
    game_dir: &Path,
    sr_file: Option<&Path>,
    fg_file: Option<&Path>,
    rr_file: Option<&Path>,
) -> DetectedDlssVersions {
    let rel_str = |p: &Path| {
        p.strip_prefix(game_dir)
            .ok()
            .map(|r| r.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|| p.to_string_lossy().to_string())
    };
    let swap_backup_dir = paths.dlss_swap_backups_dir.join(slugify(game_id));
    let has_swapped_backup = swap_backup_dir.join("swap_meta.json").is_file();

    DetectedDlssVersions {
        sr_version: sr_file.and_then(read_pe_file_version),
        fg_version: fg_file.and_then(read_pe_file_version),
        rr_version: rr_file.and_then(read_pe_file_version),
        sr_path: sr_file.map(&rel_str),
        fg_path: fg_file.map(&rel_str),
        rr_path: rr_file.map(&rel_str),
        has_swapped_backup,
    }
}

fn infer_arch_from_folder(dir: &Path) -> String {
    let dir_lower = dir.to_string_lossy().to_lowercase();
    if dir_lower.contains("win32")
        || dir_lower.contains("x86") && !dir_lower.contains("x86_64") && !dir_lower.contains("(x86)")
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

pub fn infer_api_from_pe_and_dir(pe: &PeInspection, game_dir: &Path) -> Option<String> {
    let has_imp = |needle: &str| pe.imported_dlls.iter().any(|d| d == needle);
    if has_imp("d3d12.dll")
        || game_dir.join("d3d12core.dll").exists()
        || game_dir.join("nvngx_dlss.dll").exists()
    {
        return Some("DX12".to_string());
    }
    if has_imp("vulkan-1.dll") || game_dir.join("vulkan-1.dll").exists() {
        return Some("Vulkan".to_string());
    }
    if has_imp("d3d11.dll") || has_imp("dxgi.dll") {
        return Some("DX11".to_string());
    }
    if has_imp("d3d9.dll") || has_imp("d3dx9_43.dll") || game_dir.join("d3d9.dll").exists() {
        return Some("DX9_10".to_string());
    }
    None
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
) -> Dlss5DiskInspection {
    inspect_game_dlss5_on_disk_with_pe(paths, game_id, install_path, executable, None, None)
}

pub fn inspect_game_dlss5_on_disk_with_pe(
    paths: &AppPaths,
    game_id: &str,
    install_path: &str,
    executable: &str,
    precomputed_pe: Option<&PeInspection>,
    dlss_paths: Option<(Option<&Path>, Option<&Path>, Option<&Path>)>,
) -> Dlss5DiskInspection {
    let game_dir = PathBuf::from(install_path);
    let owned_pe;
    let pe: &PeInspection = if let Some(existing_pe) = precomputed_pe {
        existing_pe
    } else {
        let exe_path = if executable.trim().is_empty() {
            find_first_exe_in_dir(&game_dir).unwrap_or_else(|| game_dir.join("game.exe"))
        } else {
            game_dir.join(executable.trim())
        };
        owned_pe = inspect_pe_executable(&exe_path);
        &owned_pe
    };

    let detected_api =
        infer_api_from_pe_and_dir(pe, &game_dir).unwrap_or_else(|| "DX11".to_string());

    let proxy_dll_name = if pe.imported_dlls.iter().any(|d| d == "opengl32.dll") {
        "opengl32.dll".to_string()
    } else {
        "dxgi.dll".to_string()
    };

    let backup_dir = paths.backups_dir.join(slugify(game_id));
    let has_backups = backup_dir.exists()
        && fs::read_dir(&backup_dir)
            .ok()
            .map(|mut it| it.next().is_some())
            .unwrap_or(false);

    if !game_dir.exists() || !game_dir.is_dir() {
        return Dlss5DiskInspection {
            install_status: "not_installed".to_string(),
            installed: false,
            exe_architecture: pe.architecture.clone(),
            detected_api,
            proxy_dll_name,
            consumer_dll_name: None,
            detected_stack_label: None,
            present_files: Vec::new(),
            missing_files: Vec::new(),
            changed_files: Vec::new(),
            original_state_backed_up: has_backups,
            in_game_hotkeys: Vec::new(),
            mod_loaded_status: "not_verified".to_string(),
            mod_loaded_detail: Some("Game folder not found".to_string()),
            neural_verified_status: "not_verified".to_string(),
            neural_verified_detail: Some("Game folder not found".to_string()),
            summary: "Game installation directory was not found on disk.".to_string(),
            detected_dlss_versions: DetectedDlssVersions::default(),
        };
    }

    let detected_dlss_versions = if let Some((sr, fg, rr)) = dlss_paths {
        detect_game_dlss_versions_from_paths(paths, game_id, &game_dir, sr, fg, rr)
    } else {
        detect_game_dlss_versions(paths, game_id, &game_dir)
    };

    let manifest_path = game_dir.join(MANIFEST_FILE);
    let has_manifest = manifest_path.exists();
    let parsed_manifest: Option<StagedManifest> = if has_manifest {
        fs::read_to_string(&manifest_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<StagedManifest>(&raw).ok())
    } else {
        None
    };

    let has_dxgi = game_dir.join("dxgi.dll").is_file();
    let has_opengl = game_dir.join("opengl32.dll").is_file();
    let has_d3d11 = game_dir.join("d3d11.dll").is_file();
    let has_proxy = has_dxgi || has_opengl || has_d3d11;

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

    let secondary_consumer = ["winmm.dll", "version.dll", "dbghelp.dll", "winhttp.dll", "wininet.dll"]
        .into_iter()
        .find(|cand| game_dir.join(cand).is_file())
        .map(String::from);

    let mut present_files = Vec::new();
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
    if has_feed_fx {
        present_files.push("reshade-shaders/Shaders/DLSS5_Feed.fx".to_string());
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

    let complete_32bit_host64 = pe.architecture == "x86"
        && has_proxy
        && !proxy_bitness_mismatch
        && has_feeder32
        && has_feed_fx
        && has_host64_exe
        && has_host64_dxgi
        && has_host64_dlssnr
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
        && (secondary_consumer.is_some() || has_renodx64 || has_opti_nr_ini);

    let complete_64bit_optiscaler = pe.architecture == "x64"
        && has_proxy
        && !proxy_bitness_mismatch
        && has_opti_nr_ini
        && has_dlssnr_root
        && has_dlss_root;

    let is_complete = complete_32bit_host64
        || complete_64bit_renodx
        || complete_64bit_feeder
        || complete_64bit_optiscaler;

    if let Some(ref manifest) = parsed_manifest {
        if !manifest.staged_relative_paths.is_empty() {
            let (drift_missing, drift_changed) = compare_manifest_drift(&game_dir, manifest);
            if !drift_changed.is_empty() || !drift_missing.is_empty() {
                let mut detail_parts = Vec::new();
                if !drift_changed.is_empty() {
                    detail_parts.push(format!("modified: {}", drift_changed.join(", ")));
                }
                if !drift_missing.is_empty() {
                    detail_parts.push(format!("missing: {}", drift_missing.join(", ")));
                }
                return Dlss5DiskInspection {
                    install_status: "files_changed".to_string(),
                    installed: false,
                    exe_architecture: pe.architecture.clone(),
                    detected_api,
                    proxy_dll_name,
                    consumer_dll_name: secondary_consumer,
                    detected_stack_label: None,
                    present_files,
                    missing_files: drift_missing,
                    changed_files: drift_changed,
                    original_state_backed_up: has_backups,
                    in_game_hotkeys: Vec::new(),
                    mod_loaded_status: "not_verified".to_string(),
                    mod_loaded_detail: Some(
                        "Files changed since last installation".to_string(),
                    ),
                    neural_verified_status: "not_verified".to_string(),
                    neural_verified_detail: Some(
                        "Files changed since last installation".to_string(),
                    ),
                    summary: format!(
                        "Files changed since last installation ({}). Nothing was overwritten automatically — click Repair to restore the selected DLSS 5 stack.",
                        detail_parts.join("; ")
                    ),
                    detected_dlss_versions,
                };
            }
        }
    }

    if is_complete {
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
                secondary_consumer.clone().or_else(|| Some("dxgi.dll".to_string())),
                vec![
                    "Insert — Open OptiScaler DLSS 5 Neural Rendering Menu".to_string(),
                    "Home — Open ReShade Overlay".to_string(),
                ],
            )
        };

        let status = if has_manifest {
            "verified"
        } else {
            "external_detected"
        };

        let runtime_verif = verify_runtime_logs_in_game_dir(
            &game_dir,
            &proxy_dll_name,
            parsed_manifest.as_ref(),
        );

        return Dlss5DiskInspection {
            install_status: status.to_string(),
            installed: true,
            exe_architecture: pe.architecture.clone(),
            detected_api,
            proxy_dll_name,
            consumer_dll_name: consumer_label,
            detected_stack_label: Some(stack_label.clone()),
            present_files,
            missing_files: Vec::new(),
            changed_files: Vec::new(),
            original_state_backed_up: has_backups,
            in_game_hotkeys: hotkeys,
            mod_loaded_status: runtime_verif.mod_loaded_status,
            mod_loaded_detail: runtime_verif.mod_loaded_detail,
            neural_verified_status: runtime_verif.neural_verified_status,
            neural_verified_detail: runtime_verif.neural_verified_detail,
            summary: if status == "verified" {
                format!("Verified staged DLSS 5 files on disk ({stack_label}).")
            } else {
                format!("Detected pre-existing external DLSS 5 files in game folder ({stack_label}).")
            },
            detected_dlss_versions,
        };
    }

    let has_partial_artifacts = has_manifest
        || has_opti_nr_ini
        || has_feeder64
        || has_feeder32
        || has_renodx64
        || has_dlssnr_root
        || has_host64_exe;

    if has_partial_artifacts {
        let mut missing = Vec::new();
        if !has_proxy {
            missing.push(format!("{proxy_dll_name} ({} ReShade proxy)", pe.architecture));
        } else if proxy_bitness_mismatch {
            missing.push(format!(
                "{proxy_dll_name} bitness mismatch (executable is {})",
                pe.architecture
            ));
        }

        if pe.architecture == "x86" {
            if !has_feeder32 {
                missing.push("dlss5-feed.addon32".to_string());
            }
            if !has_feed_fx {
                missing.push("reshade-shaders/Shaders/DLSS5_Feed.fx".to_string());
            }
            if !has_host64_exe {
                missing.push("host64/dlss5-feed-host64.exe".to_string());
            }
            if !has_host64_dlssnr {
                missing.push("host64/nvngx_dlssnr.dll".to_string());
            }
        } else {
            if !has_dlssnr_root {
                missing.push("nvngx_dlssnr.dll".to_string());
            }
            if !has_dlss_root {
                missing.push("nvngx_dlss.dll".to_string());
            }
            if !has_renodx64 && !has_feeder64 && secondary_consumer.is_none() {
                missing.push("dlss5-feed.addon64 / OptiScaler consumer DLL".to_string());
            }
        }

        return Dlss5DiskInspection {
            install_status: "incomplete".to_string(),
            installed: false,
            exe_architecture: pe.architecture.clone(),
            detected_api,
            proxy_dll_name,
            consumer_dll_name: secondary_consumer,
            detected_stack_label: None,
            present_files,
            missing_files: missing.clone(),
            changed_files: Vec::new(),
            original_state_backed_up: has_backups,
            in_game_hotkeys: Vec::new(),
            mod_loaded_status: "not_verified".to_string(),
            mod_loaded_detail: Some("Incomplete installation on disk".to_string()),
            neural_verified_status: "not_verified".to_string(),
            neural_verified_detail: Some("Incomplete installation on disk".to_string()),
            summary: format!(
                "Incomplete DLSS 5 files detected for {} executable — missing: {}. Click Repair to deploy the full pipeline.",
                pe.architecture,
                missing.join(", ")
            ),
            detected_dlss_versions,
        };
    }

    Dlss5DiskInspection {
        install_status: "not_installed".to_string(),
        installed: false,
        exe_architecture: pe.architecture.clone(),
        detected_api,
        proxy_dll_name,
        consumer_dll_name: None,
        detected_stack_label: None,
        present_files: Vec::new(),
        missing_files: Vec::new(),
        changed_files: Vec::new(),
        original_state_backed_up: has_backups,
        in_game_hotkeys: Vec::new(),
        mod_loaded_status: "not_verified".to_string(),
        mod_loaded_detail: Some("Mod files are not installed".to_string()),
        neural_verified_status: "not_verified".to_string(),
        neural_verified_detail: Some("Neural runtime not installed".to_string()),
        summary: "Clean vanilla game folder — no DLSS 5 hooks or shaders present.".to_string(),
        detected_dlss_versions,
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
/// 6. Run post-install disk verification to guarantee every required binary is active before reporting success
pub fn install_dlss5_to_game_dir_with_progress<F>(
    paths: &AppPaths,
    req: &InstallDlss5Request,
    mut on_progress: F,
) -> Result<Dlss5OperationResult, String>
where
    F: FnMut(Dlss5InstallProgressEvent),
{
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

    if !req.executable.trim().is_empty() && is_executable_running(&req.executable) {
        return Err(format!(
            "Cannot modify DLSS 5 files while '{}' is currently running. Please close the game first.",
            req.executable.trim()
        ));
    }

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

    let exe_path = if !req.executable.trim().is_empty() && game_dir.join(req.executable.trim()).is_file() {
        game_dir.join(req.executable.trim())
    } else {
        find_first_exe_in_dir(&game_dir).unwrap_or_else(|| game_dir.join(&req.executable))
    };

    let pe = inspect_pe_executable(&exe_path);
    let effective_api = if !req.api.trim().is_empty() {
        req.api.clone()
    } else {
        infer_api_from_pe_and_dir(&pe, &game_dir).unwrap_or_else(|| "DX11".to_string())
    };
    let is_32bit = pe.architecture == "x86";
    let primary_proxy = if pe.imported_dlls.iter().any(|d| d == "opengl32.dll") {
        "opengl32.dll"
    } else {
        "dxgi.dll"
    };

    emit(
        1,
        "Inspecting Game Executable & Folder",
        &format!(
            "Detected {} executable ({}) -> proxy hook `{}`.",
            pe.architecture, effective_api, primary_proxy
        ),
        "done",
    );

    // Determine exact pipeline architecture required
    let needs_feeder = is_32bit
        || !matches!(
            req.override_stack.as_str(),
            "renodx" | "optiscaler_native"
        );
    let wants_renodx_only = !is_32bit && req.override_stack == "renodx";
    let wants_lumenite = matches!(
        req.override_stack.as_str(),
        "dlss5_feeder_lumenite" | "optiscaler_dx12_bridge" | "gitc_lumenite_traa" | "dxvk_dlss5_feeder"
    );
    let wants_d3d9_wrapper = effective_api == "DX9_10"
        && (pe.imported_dlls.iter().any(|d| d == "d3d9.dll") || is_32bit);

    // STEP 2: Verify & Auto-Fetch Exact Requested Upstream Packages
    emit(
        2,
        "Verifying & Downloading Required Runtimes",
        "Checking local NGX cache for exact DLSS Super Resolution, DLSS 5 Neural Runtime, ReShade, and stack add-ons...",
        "running",
    );

    if find_exact_cached_dlss_dll(paths, &req.selected_dlss_sr_version, "nvngx_dlss.dll").is_none()
        && req.auto_download_missing
    {
        emit(
            2,
            "Verifying & Downloading Required Runtimes",
            &format!(
                "Downloading official NVIDIA nvngx_dlss.dll (v{})...",
                req.selected_dlss_sr_version
            ),
            "running",
        );
        downloads::download_dlss_to_cache(
            paths,
            &format!("dlss_sr_{}", req.selected_dlss_sr_version.replace('.', "_")),
            &req.selected_dlss_sr_version,
            "",
        )?;
    }

    if find_exact_cached_dlss_dll(paths, &req.selected_dlss_neural_version, "nvngx_dlssnr.dll")
        .is_none()
        && req.auto_download_missing
    {
        emit(
            2,
            "Verifying & Downloading Required Runtimes",
            "Downloading DLSS 5 Neural Rendering runtime (nvngx_dlssnr.dll)...",
            "running",
        );
        downloads::download_dlssnr_runtime(paths, "dlss5_nr_5_1_0")?;
    }

    let mut required_dep_ids: Vec<(&str, &str)> = vec![("reshade_addon", "crosire/reshade")];
    if wants_renodx_only {
        required_dep_ids.push(("renodx", "clshortfuse/renodx"));
    } else if !needs_feeder {
        required_dep_ids.push(("optiscaler", "optiscaler/OptiScaler"));
    } else {
        required_dep_ids.push(("dlss5_feeder", "jlrouzies-fr/DLSS5-Feeder"));
        required_dep_ids.push(("optiscaler", "optiscaler/OptiScaler"));
        if wants_lumenite {
            required_dep_ids.push(("lumenite_fx", "umar-afzaal/LumeniteFX"));
        }
        if wants_d3d9_wrapper {
            required_dep_ids.push(("dgvoodoo2", "dege-diosg/dgVoodoo2"));
        }
    }

    for (dep_id, repo) in &required_dep_ids {
        let dep_dir = paths.deps_cache_dir.join(dep_id);
        let needs_32bit_reshade = *dep_id == "reshade_addon"
            && is_32bit
            && find_file_named_recursive(&dep_dir, "reshade32.dll", 3).is_none();

        if (!is_dependency_dir_ready(dep_id, &dep_dir) || needs_32bit_reshade)
            && req.auto_download_missing
        {
            emit(
                2,
                "Verifying & Downloading Required Runtimes",
                &format!("Fetching upstream package `{dep_id}` ({repo})..."),
                "running",
            );
            if let Err(e) = downloads::sync_and_download_github_repo(paths, dep_id, repo, false) {
                if *dep_id != "dgvoodoo2" && *dep_id != "lumenite_fx" {
                    return Err(e);
                }
            }
        }
    }

    emit(
        2,
        "Verifying & Downloading Required Runtimes",
        "All required NGX and ReShade stack binaries verified in local cache.",
        "done",
    );

    // STEP 3: Back Up Vanilla Game Files Safely
    emit(
        3,
        "Backing Up Original Game Files",
        "Preserving unmodified game DLLs and configuration files for 1-click restoration...",
        "running",
    );

    let backup_dir = paths.backups_dir.join(slugify(&req.game_id));
    fs::create_dir_all(&backup_dir)
        .map_err(|e| format!("Failed creating backup folder: {e}"))?;

    let pre_install_log_mtimes = collect_log_mtimes(&game_dir);

    let prior_manifest: Option<StagedManifest> = fs::read_to_string(game_dir.join(MANIFEST_FILE))
        .ok()
        .and_then(|raw| serde_json::from_str::<StagedManifest>(&raw).ok());

    if let Some(ref pm) = prior_manifest {
        let (_missing, modified_since_install) = compare_manifest_drift(&game_dir, pm);
        if !modified_since_install.is_empty() {
            let modified_backup_dir = backup_dir.join("pre_repair_modified");
            let _ = fs::create_dir_all(&modified_backup_dir);
            for rel in &modified_since_install {
                let src = game_dir.join(rel);
                if src.is_file() {
                    let safe_leaf = rel.replace(['/', '\\'], "__");
                    let _ = fs::copy(&src, modified_backup_dir.join(safe_leaf));
                }
            }
        }
    }

    let prior_staged_set: HashSet<String> = prior_manifest
        .as_ref()
        .map(|m| {
            let mut set = HashSet::new();
            for rel in &m.staged_relative_paths {
                set.insert(rel.to_lowercase());
            }
            for f in &m.staged_files {
                let clean = f.split(" (").next().unwrap_or(f).trim().to_lowercase();
                set.insert(clean);
            }
            set
        })
        .unwrap_or_default();

    let secondary_proxy = pick_secondary_proxy_dll(&pe, &game_dir, &prior_staged_set);

    let mut backed_up_files = Vec::new();
    for protected in [
        "nvngx_dlss.dll",
        "nvngx_dlssg.dll",
        "nvngx_dlssd.dll",
        "nvngx_dlssnr.dll",
        "dxgi.dll",
        "opengl32.dll",
        "d3d11.dll",
        "d3d9.dll",
        "dgVoodoo.conf",
        "winmm.dll",
        "version.dll",
        "dbghelp.dll",
        "winhttp.dll",
        "wininet.dll",
        "ReShade.ini",
        "ReShadePreset.ini",
        "OptiScaler.ini",
    ] {
        let src = game_dir.join(protected);
        let dst = backup_dir.join(protected);
        if dst.exists() {
            backed_up_files.push(protected.to_string());
            continue;
        }
        if src.exists() && src.is_file() && !prior_staged_set.contains(&protected.to_lowercase()) {
            fs::copy(&src, &dst)
                .map_err(|e| format!("Failed backing up {protected}: {e}"))?;
            backed_up_files.push(protected.to_string());
        }
    }

    // Remove previously staged stack artifacts before staging the new stack so switching
    // between stacks (e.g., Feeder -> RenoDX or 32-bit <-> 64-bit) leaves no orphan files.
    if let Some(ref pm) = prior_manifest {
        for rel in &pm.staged_relative_paths {
            let target = game_dir.join(rel);
            if target.is_file() {
                let _ = fs::remove_file(&target);
            }
        }
        for dir_rel in &pm.staged_dirs {
            if dir_rel == "host64" || dir_rel == "OptiScaler" {
                let _ = fs::remove_dir_all(game_dir.join(dir_rel));
            }
        }
    }

    emit(
        3,
        "Backing Up Original Game Files",
        &format!("Backed up {} original file(s) safely.", backed_up_files.len()),
        "done",
    );

    // STEP 4: Deploy Architecture-Matched Hooks, Shaders & Neural Runtimes
    emit(
        4,
        "Deploying Proxy DLLs, Add-ons & Neural Runtime",
        &format!(
            "Staging {} hooks into {}...",
            pe.architecture,
            game_dir.display()
        ),
        "running",
    );

    let mut staged_labels: Vec<String> = Vec::new();
    let mut staged_rel_paths: Vec<String> = Vec::new();
    let mut staged_dirs: Vec<String> = Vec::new();
    let staged_count = std::cell::Cell::new(0usize);

    let stage_step_result: Result<(), String> = (|| {
        let mut record_file = |rel: &str, label: Option<String>| {
            let norm = rel.replace('\\', "/");
            if !staged_rel_paths.iter().any(|p| p.eq_ignore_ascii_case(&norm)) {
                staged_rel_paths.push(norm.clone());
            }
            let disp = label.unwrap_or(norm);
            if !staged_labels.iter().any(|l| l == &disp) {
                staged_labels.push(disp);
                staged_count.set(staged_count.get() + 1);
            }
        };

        let reshade_cache = paths.deps_cache_dir.join("reshade_addon");
        let feeder_cache = paths.deps_cache_dir.join("dlss5_feeder");
        let optiscaler_cache = paths.deps_cache_dir.join("optiscaler");
        let renodx_cache = paths.deps_cache_dir.join("renodx");
        let lumenite_cache = paths.deps_cache_dir.join("lumenite_fx");
        let dgvoodoo_cache = paths.deps_cache_dir.join("dgvoodoo2");

        let cached_sr_dll =
            find_cached_dlss_dll(paths, &req.selected_dlss_sr_version, "nvngx_dlss.dll").or_else(
                || {
                    find_file_named_recursive(
                        &paths.deps_cache_dir.join("nvidia_dlss_sdk"),
                        "nvngx_dlss.dll",
                        3,
                    )
                },
            );
        let cached_nr_dll = find_cached_dlss_dll(
            paths,
            &req.selected_dlss_neural_version,
            "nvngx_dlssnr.dll",
        )
        .or_else(|| find_file_named_recursive(&renodx_cache, "nvngx_dlssnr.dll", 3));

        if is_32bit {
            let reshade32 = find_file_named_recursive(&reshade_cache, "reshade32.dll", 3)
                .ok_or_else(|| {
                    "Missing ReShade32.dll in cache for 32-bit game executable.".to_string()
                })?;
            let reshade64 = find_file_named_recursive(&reshade_cache, "reshade64.dll", 3)
                .ok_or_else(|| {
                    "Missing ReShade64.dll in cache for 64-bit neural host.".to_string()
                })?;
            let addon32 = find_file_named_recursive(&feeder_cache, "dlss5-feed.addon32", 3)
                .ok_or_else(|| {
                    "Missing dlss5-feed.addon32 in DLSS5-Feeder cache.".to_string()
                })?;
            let host64_exe = find_file_named_recursive(&feeder_cache, "dlss5-feed-host64.exe", 4)
                .ok_or_else(|| {
                    "Missing dlss5-feed-host64.exe in DLSS5-Feeder cache.".to_string()
                })?;
            let nr_dll = cached_nr_dll.ok_or_else(|| {
                "Missing nvngx_dlssnr.dll in local cache — check internet connection and retry."
                    .to_string()
            })?;
            let sr_dll = cached_sr_dll.ok_or_else(|| {
                "Missing nvngx_dlss.dll in local cache — check internet connection and retry."
                    .to_string()
            })?;

            fs::copy(&reshade32, game_dir.join(primary_proxy))
                .map_err(|e| format!("Failed copying 32-bit {primary_proxy}: {e}"))?;
            record_file(
                primary_proxy,
                Some(format!("{primary_proxy} (ReShade 32-bit Hook)")),
            );

            fs::copy(&addon32, game_dir.join("dlss5-feed.addon32"))
                .map_err(|e| format!("Failed copying dlss5-feed.addon32: {e}"))?;
            record_file("dlss5-feed.addon32", None);

            stage_feeder_and_lumenite_shaders(
                &feeder_cache,
                &reshade_cache,
                if wants_lumenite {
                    Some(&lumenite_cache)
                } else {
                    None
                },
                &game_dir,
                &mut record_file,
            )?;
            staged_dirs.push("reshade-shaders".to_string());

            if wants_d3d9_wrapper && !game_dir.join("d3d9.dll").exists() {
                if let Some(d3d9_x86) = find_d3d9_for_arch(&dgvoodoo_cache, "x86") {
                    if fs::copy(&d3d9_x86, game_dir.join("d3d9.dll")).is_ok() {
                        record_file(
                            "d3d9.dll",
                            Some("d3d9.dll (dgVoodoo2 x86 D3D9->DX11)".to_string()),
                        );
                        write_dgvoodoo_conf(&game_dir.join("dgVoodoo.conf"));
                        record_file("dgVoodoo.conf", None);
                    }
                }
            }

            let host64_dir = game_dir.join("host64");
            fs::create_dir_all(&host64_dir)
                .map_err(|e| format!("Failed creating host64 directory: {e}"))?;
            staged_dirs.push("host64".to_string());

            fs::copy(&host64_exe, host64_dir.join("dlss5-feed-host64.exe"))
                .map_err(|e| format!("Failed staging dlss5-feed-host64.exe: {e}"))?;
            record_file("host64/dlss5-feed-host64.exe", None);

            fs::copy(&reshade64, host64_dir.join("dxgi.dll"))
                .map_err(|e| format!("Failed staging host64/dxgi.dll: {e}"))?;
            record_file("host64/dxgi.dll", None);

            fs::copy(&sr_dll, host64_dir.join("nvngx_dlss.dll"))
                .map_err(|e| format!("Failed staging host64/nvngx_dlss.dll: {e}"))?;
            record_file(
                "host64/nvngx_dlss.dll",
                Some(format!(
                    "host64/nvngx_dlss.dll (v{})",
                    req.selected_dlss_sr_version
                )),
            );

            fs::copy(&nr_dll, host64_dir.join("nvngx_dlssnr.dll"))
                .map_err(|e| format!("Failed staging host64/nvngx_dlssnr.dll: {e}"))?;
            record_file(
                "host64/nvngx_dlssnr.dll",
                Some(format!(
                    "host64/nvngx_dlssnr.dll (v{})",
                    req.selected_dlss_neural_version
                )),
            );

            stage_64bit_consumer_into_dir(
                &optiscaler_cache,
                &renodx_cache,
                &host64_dir,
                "winmm.dll",
            )?;
            if host64_dir.join("winmm.dll").exists() {
                record_file(
                    "host64/winmm.dll",
                    Some("host64/winmm.dll (OptiScaler-NR x64)".to_string()),
                );
            } else if host64_dir.join("renodx-dlss5.addon64").exists() {
                record_file("host64/renodx-dlss5.addon64", None);
            }

            fs::write(host64_dir.join("ReShade.ini"), "[GENERAL]\n[ADDON]\nAddonPath=.\\\n")
                .map_err(|e| format!("Failed writing host64/ReShade.ini: {e}"))?;
            record_file("host64/ReShade.ini", None);

            let host_opti_ini = build_optiscaler_nr_ini(req);
            fs::write(host64_dir.join("OptiScaler.ini"), host_opti_ini)
                .map_err(|e| format!("Failed writing host64/OptiScaler.ini: {e}"))?;
            record_file("host64/OptiScaler.ini", None);
        } else {
            let sr_dll = cached_sr_dll.ok_or_else(|| {
                "Missing nvngx_dlss.dll in local cache — check internet connection and retry."
                    .to_string()
            })?;
            fs::copy(&sr_dll, game_dir.join("nvngx_dlss.dll"))
                .map_err(|e| format!("Failed staging nvngx_dlss.dll: {e}"))?;
            record_file(
                "nvngx_dlss.dll",
                Some(format!("nvngx_dlss.dll (v{})", req.selected_dlss_sr_version)),
            );

            if let Some(nr_dll) = cached_nr_dll {
                fs::copy(&nr_dll, game_dir.join("nvngx_dlssnr.dll"))
                    .map_err(|e| format!("Failed staging nvngx_dlssnr.dll: {e}"))?;
                record_file(
                    "nvngx_dlssnr.dll",
                    Some(format!(
                        "nvngx_dlssnr.dll (v{})",
                        req.selected_dlss_neural_version
                    )),
                );
            } else {
                return Err("Missing nvngx_dlssnr.dll in local cache — download DLSS 5 Neural Runtime in Settings or retry with internet enabled.".to_string());
            }

            if let Some(reshade64) = find_file_named_recursive(&reshade_cache, "reshade64.dll", 3)
            {
                fs::copy(&reshade64, game_dir.join(primary_proxy))
                    .map_err(|e| format!("Failed staging {primary_proxy}: {e}"))?;
                record_file(
                    primary_proxy,
                    Some(format!("{primary_proxy} (ReShade 64-bit Add-on Host)")),
                );
            } else if req.override_stack == "optiscaler_native" {
                let opti_dll = find_optiscaler_dll(&optiscaler_cache)
                    .ok_or_else(|| "Missing OptiScaler.dll in local cache.".to_string())?;
                fs::copy(&opti_dll, game_dir.join(primary_proxy))
                    .map_err(|e| format!("Failed staging {primary_proxy}: {e}"))?;
                record_file(
                    primary_proxy,
                    Some(format!("{primary_proxy} (OptiScaler-NR Hook)")),
                );
            } else {
                return Err("Missing ReShade64.dll in local cache.".to_string());
            }

            if wants_renodx_only {
                let renodx_addon =
                    find_file_named_recursive(&renodx_cache, "renodx-dlss5.addon64", 3)
                        .or_else(|| find_file_named_recursive(&renodx_cache, "renodx.addon64", 3))
                        .ok_or_else(|| {
                            "Missing renodx-dlss5.addon64 in local cache.".to_string()
                        })?;
                fs::copy(&renodx_addon, game_dir.join("renodx-dlss5.addon64"))
                    .map_err(|e| format!("Failed staging renodx-dlss5.addon64: {e}"))?;
                record_file("renodx-dlss5.addon64", None);
            } else if !needs_feeder {
                if game_dir.join(primary_proxy).exists()
                    && find_file_named_recursive(&reshade_cache, "reshade64.dll", 3).is_some()
                {
                    stage_64bit_consumer_into_dir(
                        &optiscaler_cache,
                        &renodx_cache,
                        &game_dir,
                        &secondary_proxy,
                    )?;
                    if game_dir.join(&secondary_proxy).exists() {
                        record_file(
                            &secondary_proxy,
                            Some(format!("{secondary_proxy} (OptiScaler-NR Hook)")),
                        );
                    }
                } else {
                    copy_optiscaler_support_dir(&optiscaler_cache, &game_dir);
                }
                if game_dir.join("OptiScaler").is_dir() {
                    staged_dirs.push("OptiScaler".to_string());
                }
            } else {
                let addon64 =
                    find_file_named_recursive(&feeder_cache, "dlss5-feed.addon64", 3)
                        .or_else(|| {
                            find_file_named_recursive(&feeder_cache, "dlss5-feeder.addon64", 3)
                        })
                        .ok_or_else(|| {
                            "Missing dlss5-feed.addon64 in DLSS5-Feeder cache.".to_string()
                        })?;
                fs::copy(&addon64, game_dir.join("dlss5-feed.addon64"))
                    .map_err(|e| format!("Failed staging dlss5-feed.addon64: {e}"))?;
                record_file("dlss5-feed.addon64", None);

                if let Some(helper64) =
                    find_file_named_recursive(&feeder_cache, "dlss5-feed-helper.addon64", 3)
                {
                    if fs::copy(&helper64, game_dir.join("dlss5-feed-helper.addon64")).is_ok() {
                        record_file("dlss5-feed-helper.addon64", None);
                    }
                }

                stage_feeder_and_lumenite_shaders(
                    &feeder_cache,
                    &reshade_cache,
                    if wants_lumenite {
                        Some(&lumenite_cache)
                    } else {
                        None
                    },
                    &game_dir,
                    &mut record_file,
                )?;
                staged_dirs.push("reshade-shaders".to_string());

                stage_64bit_consumer_into_dir(
                    &optiscaler_cache,
                    &renodx_cache,
                    &game_dir,
                    &secondary_proxy,
                )?;
                if game_dir.join(&secondary_proxy).exists() {
                    record_file(
                        &secondary_proxy,
                        Some(format!("{secondary_proxy} (OptiScaler-NR Consumer)")),
                    );
                } else if game_dir.join("renodx-dlss5.addon64").exists() {
                    record_file("renodx-dlss5.addon64", None);
                }
                if game_dir.join("OptiScaler").is_dir() {
                    staged_dirs.push("OptiScaler".to_string());
                }

                if wants_d3d9_wrapper && !game_dir.join("d3d9.dll").exists() {
                    if let Some(d3d9_x64) = find_d3d9_for_arch(&dgvoodoo_cache, "x64") {
                        if fs::copy(&d3d9_x64, game_dir.join("d3d9.dll")).is_ok() {
                            record_file(
                                "d3d9.dll",
                                Some("d3d9.dll (dgVoodoo2 x64 D3D9->DX11)".to_string()),
                            );
                            write_dgvoodoo_conf(&game_dir.join("dgVoodoo.conf"));
                            record_file("dgVoodoo.conf", None);
                        }
                    }
                }
            }
        }

        // STEP 5 Config generation inside transactional rollback scope
        emit(
            4,
            "Deploying Proxy DLLs, Add-ons & Neural Runtime",
            &format!("Staged {} runtime file(s).", staged_count.get()),
            "done",
        );

        emit(
            5,
            "Writing ReShade & Neural Rendering Configs",
            "Configuring automatic DLSS5_Feed.fx preset, [DlssNr] Enabled=true, and in-game overlay hotkeys...",
            "running",
        );

        let reshade_ini = build_reshade_ini(needs_feeder);
        fs::write(game_dir.join("ReShade.ini"), reshade_ini)
            .map_err(|e| format!("Failed writing ReShade.ini: {e}"))?;
        record_file("ReShade.ini", None);

        if needs_feeder {
            let has_lumaflow = game_dir
                .join("reshade-shaders")
                .join("Shaders")
                .join("lumenite_lumaflow.fx")
                .is_file();
            let preset_ini = build_reshade_preset_ini(has_lumaflow);
            fs::write(game_dir.join("ReShadePreset.ini"), preset_ini)
                .map_err(|e| format!("Failed writing ReShadePreset.ini: {e}"))?;
            record_file("ReShadePreset.ini", None);
        }

        if !is_32bit {
            let opti_ini = build_optiscaler_nr_ini(req);
            fs::write(game_dir.join("OptiScaler.ini"), opti_ini)
                .map_err(|e| format!("Failed writing OptiScaler.ini: {e}"))?;
            record_file("OptiScaler.ini", None);
        }

        Ok(())
    })();

    if let Err(stage_err) = stage_step_result {
        for rel in &staged_rel_paths {
            let target = game_dir.join(rel);
            if target.is_file() {
                let _ = fs::remove_file(&target);
            }
        }
        for dir_rel in &staged_dirs {
            if dir_rel == "host64" || dir_rel == "OptiScaler" {
                let _ = fs::remove_dir_all(game_dir.join(dir_rel));
            } else if dir_rel == "reshade-shaders" {
                remove_empty_dirs_recursive(&game_dir.join(dir_rel));
            }
        }
        for bkp_name in &backed_up_files {
            let bkp_src = backup_dir.join(bkp_name);
            if bkp_src.is_file() {
                let _ = fs::copy(&bkp_src, game_dir.join(bkp_name));
            }
        }
        return Err(stage_err);
    }

    let mut file_hashes = HashMap::new();
    for rel in &staged_rel_paths {
        if is_hash_tracked_artifact(rel) {
            let full = game_dir.join(rel);
            if let (Ok(meta), Ok(sha256)) = (fs::metadata(&full), compute_file_sha256_hex(&full)) {
                file_hashes.insert(
                    rel.clone(),
                    StagedFileRecord {
                        sha256,
                        size_bytes: meta.len(),
                    },
                );
            }
        }
    }

    let manifest = StagedManifest {
        game_id: req.game_id.clone(),
        override_stack: req.override_stack.clone(),
        exe_architecture: pe.architecture.clone(),
        dlss_sr_version: req.selected_dlss_sr_version.clone(),
        dlss_neural_version: req.selected_dlss_neural_version.clone(),
        staged_files: staged_labels.clone(),
        staged_relative_paths: staged_rel_paths,
        staged_dirs,
        backed_up_files: backed_up_files.clone(),
        backup_dir: backup_dir.to_string_lossy().to_string(),
        installed_at_epoch_ms: now_epoch_ms(),
        last_launched_at_epoch_ms: 0,
        pre_install_log_mtimes,
        file_hashes,
    };
    let manifest_json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("Failed serializing manifest: {e}"))?;
    fs::write(game_dir.join(MANIFEST_FILE), manifest_json)
        .map_err(|e| format!("Failed writing restoration manifest: {e}"))?;

    emit(
        5,
        "Writing ReShade & Neural Rendering Configs",
        "Wrote ReShade.ini, ReShadePreset.ini, and OptiScaler.ini.",
        "done",
    );

    // STEP 6: Post-Install Disk Verification
    emit(
        6,
        "Verifying Installed Files on Disk",
        "Checking proxy DLL bitness, neural runtime presence, and shader compilation paths...",
        "running",
    );

    let inspection = inspect_game_dlss5_on_disk_with_pe(
        paths,
        &req.game_id,
        &req.install_path,
        &req.executable,
        Some(&pe),
        None,
    );

    if !inspection.installed {
        let err_msg = format!(
            "Post-install verification failed: {}",
            inspection.summary
        );
        emit(6, "Verifying Installed Files on Disk", &err_msg, "error");
        return Err(err_msg);
    }

    let done_msg = format!(
        "Verified DLSS 5 Neural Rendering ({}) in {}. Launch the game and press Alt+C (DLSS 5 Feeder) or Home (ReShade) to verify live!",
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
    executable: &str,
) -> Result<Dlss5OperationResult, String> {
    if !executable.trim().is_empty() && is_executable_running(executable) {
        return Err(format!(
            "Cannot uninstall DLSS 5 files while '{}' is currently running. Close the game first.",
            executable.trim()
        ));
    }

    let game_dir = PathBuf::from(install_path);
    if !game_dir.exists() || !game_dir.is_dir() {
        return Err(format!(
            "Game executable folder does not exist on disk: {}",
            install_path
        ));
    }

    let manifest_path = game_dir.join(MANIFEST_FILE);
    let backup_dir = paths.backups_dir.join(slugify(game_id));
    let mut restored_files = Vec::new();
    let mut failed_removals = Vec::new();

    if let Ok(raw) = fs::read_to_string(&manifest_path) {
        if let Ok(manifest) = serde_json::from_str::<StagedManifest>(&raw) {
            for rel in &manifest.staged_relative_paths {
                let target = game_dir.join(rel);
                if target.exists() && target.is_file() {
                    if let Err(err) = fs::remove_file(&target) {
                        failed_removals.push(format!("{rel} ({err})"));
                    }
                }
            }
            for staged in &manifest.staged_files {
                let clean_name = staged.split(" (").next().unwrap_or(staged).trim();
                let target = game_dir.join(clean_name);
                if target.exists() && target.is_file() {
                    if let Err(err) = fs::remove_file(&target) {
                        failed_removals.push(format!("{clean_name} ({err})"));
                    }
                }
            }
            for dir_rel in &manifest.staged_dirs {
                let d = game_dir.join(dir_rel);
                if dir_rel == "host64" || dir_rel == "OptiScaler" {
                    if d.exists() {
                        if let Err(err) = fs::remove_dir_all(&d) {
                            failed_removals.push(format!("{dir_rel} ({err})"));
                        }
                    }
                } else if dir_rel == "reshade-shaders" {
                    remove_empty_dirs_recursive(&d);
                }
            }
        }
        if failed_removals.is_empty() {
            let _ = fs::remove_file(&manifest_path);
        } else {
            return Err(format!(
                "Could not remove locked file(s): {}. Close any background processes holding game DLLs and retry.",
                failed_removals.join(", ")
            ));
        }
    }

    if backup_dir.exists() {
        if let Ok(entries) = fs::read_dir(&backup_dir) {
            for entry in entries.flatten() {
                let src = entry.path();
                if src.is_file() {
                    if let Some(name) = src.file_name().and_then(|s| s.to_str()) {
                        let dst = game_dir.join(name);
                        fs::copy(&src, &dst)
                            .map_err(|e| format!("Failed restoring original {name}: {e}"))?;
                        restored_files.push(name.to_string());
                    }
                }
            }
        }
        let _ = fs::remove_dir_all(&backup_dir);
    }

    let post_inspect = inspect_game_dlss5_on_disk(paths, game_id, install_path, executable);

    Ok(Dlss5OperationResult {
        success: true,
        installed_files: Vec::new(),
        backed_up_files: restored_files.clone(),
        backup_dir: backup_dir.to_string_lossy().to_string(),
        message: if restored_files.is_empty() {
            format!("Removed all staged DLSS 5 files from {}.", game_dir.display())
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

pub fn inspect_game_dlss_versions(
    paths: &AppPaths,
    game_id: &str,
    install_path: &str,
) -> Result<DetectedDlssVersions, String> {
    let game_dir = PathBuf::from(install_path.trim());
    if !game_dir.exists() || !game_dir.is_dir() {
        return Err(format!(
            "Game installation directory does not exist on disk: {}",
            install_path
        ));
    }
    Ok(detect_game_dlss_versions(paths, game_id, &game_dir))
}

/// Standalone Per-Game DLSS DLL Swapper: swaps `nvngx_dlss.dll`, `nvngx_dlssg.dll`, and/or
/// `nvngx_dlssd.dll` inside `install_path` (at their exact existing subpaths or exe folder),
/// preserving original game DLLs once in `backups/dlss_dll_swaps/<slug>/`.
pub fn swap_game_dlss_dlls(
    paths: &AppPaths,
    game_id: &str,
    install_path: &str,
    executable: &str,
    sr_version: Option<&str>,
    fg_version: Option<&str>,
    rr_version: Option<&str>,
) -> Result<DlssSwapResult, String> {
    if !executable.trim().is_empty() && is_executable_running(executable) {
        return Err(format!(
            "Cannot swap DLSS DLLs while '{}' is running. Please close the game first.",
            executable.trim()
        ));
    }
    let game_dir = PathBuf::from(install_path.trim());
    if !game_dir.is_dir() {
        return Err(format!(
            "Game directory does not exist: {}",
            install_path
        ));
    }

    let requested = [
        ("dlss_sr", "nvngx_dlss.dll", sr_version),
        ("dlss_fg", "nvngx_dlssg.dll", fg_version),
        ("dlss_rr", "nvngx_dlssd.dll", rr_version),
    ];

    let swap_backup_dir = paths.dlss_swap_backups_dir.join(slugify(game_id));
    fs::create_dir_all(&swap_backup_dir)
        .map_err(|e| format!("Failed creating DLSS swap backup dir: {e}"))?;
    let meta_path = swap_backup_dir.join("swap_meta.json");
    let mut meta: DlssSwapBackupMeta = fs::read_to_string(&meta_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| DlssSwapBackupMeta {
            game_dir: game_dir.to_string_lossy().to_string(),
            entries: HashMap::new(),
        });

    let exe_parent = if !executable.trim().is_empty() {
        game_dir
            .join(executable.trim())
            .parent()
            .filter(|p| p.is_dir())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| game_dir.clone())
    } else {
        game_dir.clone()
    };

    let mut swapped_files = Vec::new();
    for (prefix, dll_lower, ver_opt) in requested {
        let Some(ver) = ver_opt.map(str::trim).filter(|v| !v.is_empty()) else {
            continue;
        };

        let cached = match find_exact_cached_dlss_dll(paths, ver, dll_lower) {
            Some(p) => p,
            None => {
                let tag = format!("{prefix}_{}", ver.replace('.', "_"));
                let _ = downloads::download_dlss_to_cache(paths, &tag, ver, "");
                find_exact_cached_dlss_dll(paths, ver, dll_lower).ok_or_else(|| {
                    format!(
                        "Cached {dll_lower} v{ver} was not found locally and could not be downloaded."
                    )
                })?
            }
        };

        let dst_path = find_file_named_recursive(&game_dir, dll_lower, 3)
            .unwrap_or_else(|| exe_parent.join(dll_lower));
        let rel_dst = dst_path
            .strip_prefix(&game_dir)
            .ok()
            .map(|r| r.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|| dll_lower.to_string());

        let backup_leaf = format!("{}.vanilla", rel_dst.replace(['/', '\\'], "__"));
        if dst_path.is_file() && !meta.entries.contains_key(&backup_leaf) {
            fs::copy(&dst_path, swap_backup_dir.join(&backup_leaf))
                .map_err(|e| format!("Failed backing up original {rel_dst}: {e}"))?;
            meta.entries.insert(backup_leaf, rel_dst.clone());
        } else if !dst_path.exists() && !meta.entries.contains_key(&backup_leaf) {
            // Sentinel marks added DLL so restore can remove it cleanly if it did not exist originally
            meta.entries
                .insert(format!("__ADDED__:{rel_dst}"), rel_dst.clone());
        }

        if let Some(parent) = dst_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed creating target dir for {rel_dst}: {e}"))?;
        }
        fs::copy(&cached, &dst_path)
            .map_err(|e| format!("Failed copying {dll_lower} v{ver} into game folder: {e}"))?;
        swapped_files.push(format!("{rel_dst} -> v{ver}"));
    }

    if swapped_files.is_empty() {
        return Err("No DLSS DLL component was selected to swap.".to_string());
    }

    let meta_json = serde_json::to_string_pretty(&meta)
        .map_err(|e| format!("Failed serializing DLSS swap backup metadata: {e}"))?;
    fs::write(&meta_path, meta_json)
        .map_err(|e| format!("Failed writing DLSS swap backup metadata: {e}"))?;

    let versions = detect_game_dlss_versions(paths, game_id, &game_dir);
    Ok(DlssSwapResult {
        success: true,
        swapped_files: swapped_files.clone(),
        message: format!("Swapped {} in {}.", swapped_files.join(", "), game_dir.display()),
        versions,
    })
}

/// Restores original game `nvngx_dlss*.dll` binaries backed up by Standalone Swapper.
pub fn restore_game_dlss_dlls(
    paths: &AppPaths,
    game_id: &str,
    install_path: &str,
    executable: &str,
) -> Result<DlssSwapResult, String> {
    if !executable.trim().is_empty() && is_executable_running(executable) {
        return Err(format!(
            "Cannot restore DLSS DLLs while '{}' is running. Please close the game first.",
            executable.trim()
        ));
    }
    let game_dir = PathBuf::from(install_path.trim());
    let swap_backup_dir = paths.dlss_swap_backups_dir.join(slugify(game_id));
    let meta_path = swap_backup_dir.join("swap_meta.json");
    let raw_meta = fs::read_to_string(&meta_path)
        .map_err(|_| "No original DLSS DLL backup metadata found for this game.".to_string())?;
    let meta: DlssSwapBackupMeta = serde_json::from_str(&raw_meta)
        .map_err(|e| format!("Corrupt DLSS swap backup metadata: {e}"))?;

    let mut restored = Vec::new();
    for (key, rel_path) in &meta.entries {
        let target = game_dir.join(rel_path);
        if key.starts_with("__ADDED__:") {
            if target.is_file() {
                fs::remove_file(&target)
                    .map_err(|e| format!("Failed removing added {rel_path}: {e}"))?;
                restored.push(format!("Removed {rel_path}"));
            }
        } else {
            let src = swap_backup_dir.join(key);
            if src.is_file() {
                if let Some(parent) = target.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                fs::copy(&src, &target)
                    .map_err(|e| format!("Failed restoring {rel_path}: {e}"))?;
                restored.push(rel_path.clone());
            }
        }
    }

    fs::remove_dir_all(&swap_backup_dir)
        .map_err(|e| format!("Restored DLLs, but failed clearing backup directory: {e}"))?;

    let versions = detect_game_dlss_versions(paths, game_id, &game_dir);
    Ok(DlssSwapResult {
        success: true,
        swapped_files: restored.clone(),
        message: format!("Restored {} original DLSS file(s).", restored.len()),
        versions,
    })
}

fn pick_secondary_proxy_dll(
    pe: &PeInspection,
    game_dir: &Path,
    prior_staged: &HashSet<String>,
) -> String {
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
            return cand.to_string();
        }
    }
    for cand in candidates {
        let occupied = game_dir.join(cand).exists() && !prior_staged.contains(cand);
        if !occupied {
            return cand.to_string();
        }
    }
    "winmm.dll".to_string()
}

fn find_optiscaler_dll(optiscaler_cache: &Path) -> Option<PathBuf> {
    find_file_named_recursive(optiscaler_cache, "optiscaler.dll", 3)
        .or_else(|| find_file_named_recursive(optiscaler_cache, "nvngx.dll", 3))
}

fn stage_64bit_consumer_into_dir(
    optiscaler_cache: &Path,
    renodx_cache: &Path,
    dest_dir: &Path,
    consumer_dll_name: &str,
) -> Result<(), String> {
    if let Some(opti_dll) = find_optiscaler_dll(optiscaler_cache) {
        fs::copy(&opti_dll, dest_dir.join(consumer_dll_name))
            .map_err(|e| format!("Failed copying OptiScaler consumer {consumer_dll_name}: {e}"))?;
        copy_optiscaler_support_dir(optiscaler_cache, dest_dir);
        return Ok(());
    }
    if let Some(renodx_addon) = find_file_named_recursive(renodx_cache, "renodx-dlss5.addon64", 3)
        .or_else(|| find_file_named_recursive(renodx_cache, "renodx.addon64", 3))
    {
        fs::copy(&renodx_addon, dest_dir.join("renodx-dlss5.addon64"))
            .map_err(|e| format!("Failed copying renodx-dlss5.addon64: {e}"))?;
        return Ok(());
    }
    Err("Neither OptiScaler.dll nor renodx-dlss5.addon64 was found in local cache.".to_string())
}

fn copy_optiscaler_support_dir(optiscaler_cache: &Path, dest_dir: &Path) {
    if let Some(sub) = find_subdir_named_recursive(optiscaler_cache, "optiscaler", 2) {
        let _ = copy_dir_recursive(&sub, &dest_dir.join("OptiScaler"));
    }
}

fn stage_feeder_and_lumenite_shaders<R>(
    feeder_cache: &Path,
    reshade_cache: &Path,
    lumenite_cache: Option<&Path>,
    game_dir: &Path,
    record_file: &mut R,
) -> Result<(), String>
where
    R: FnMut(&str, Option<String>),
{
    let shaders_out = game_dir.join("reshade-shaders").join("Shaders");
    let textures_out = game_dir.join("reshade-shaders").join("Textures");
    fs::create_dir_all(&shaders_out)
        .map_err(|e| format!("Failed creating reshade-shaders/Shaders: {e}"))?;
    fs::create_dir_all(&textures_out)
        .map_err(|e| format!("Failed creating reshade-shaders/Textures: {e}"))?;

    let feed_fx = find_file_named_recursive(feeder_cache, "dlss5_feed.fx", 4)
        .ok_or_else(|| "Missing DLSS5_Feed.fx in DLSS5-Feeder cache.".to_string())?;
    fs::copy(&feed_fx, shaders_out.join("DLSS5_Feed.fx"))
        .map_err(|e| format!("Failed copying DLSS5_Feed.fx: {e}"))?;
    record_file("reshade-shaders/Shaders/DLSS5_Feed.fx", None);

    for header in ["ReShade.fxh", "ReShadeUI.fxh", "DrawText.fxh"] {
        if let Some(hdr_src) = find_file_named_recursive(reshade_cache, &header.to_lowercase(), 3) {
            if fs::copy(&hdr_src, shaders_out.join(header)).is_ok() {
                record_file(&format!("reshade-shaders/Shaders/{header}"), None);
            }
        }
    }

    if let Some(lum_root) = lumenite_cache {
        if lum_root.exists() {
            if let Some(lum_shaders) = find_subdir_named_recursive(lum_root, "shaders", 3) {
                let mut copied = Vec::new();
                copy_dir_filtered_track(&lum_shaders, &shaders_out, "reshade-shaders/Shaders", &mut copied);
                for rel in copied {
                    record_file(&rel, None);
                }
            }
            if let Some(lum_tex) = find_subdir_named_recursive(lum_root, "textures", 3) {
                let mut copied = Vec::new();
                copy_dir_filtered_track(&lum_tex, &textures_out, "reshade-shaders/Textures", &mut copied);
                for rel in copied {
                    record_file(&rel, None);
                }
            }
        }
    }

    Ok(())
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

fn build_reshade_preset_ini(has_lumaflow: bool) -> String {
    if has_lumaflow {
        "Techniques=LumaFlow@lumenite_lumaflow.fx,DLSS5_Feed@DLSS5_Feed.fx\nTechniqueSorting=LumaFlow@lumenite_lumaflow.fx,DLSS5_Feed@DLSS5_Feed.fx\n\n[DLSS5_Feed.fx]\nPreprocessorDefinitions=DLSS5_MV_PROVIDER=2\n".to_string()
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
        "; Generated by ngx-inspector v{}\n; Game: {}\n\n[DlssNr]\nEnabled=true\nRenderScalePercent={}\n\n[DLSS]\nEnabled=true\nRenderPresetOverride=true\n\n[Upscalers]\nDx12Upscaler=dlss\nDx11Upscaler=dlss\nVulkanUpscaler=dlss\nOverrideMode={}\nQualityRatio={}\n\n[Spoofing]\nDxgi=false\nStreamlineSpoofing=false\n\n[Menu]\nOverlayMenu=true\nShortcutKey=45\n\n[DLSS5Neural]\nStack={}\nNeuralVersion={}\nNeuralModelScalePercent={}\nNexus222FrameGenMode={}\nNexus222Profile={}\n",
        env!("CARGO_PKG_VERSION"),
        req.game_title,
        req.neural_model_scale,
        req.upscaler_mode,
        quality_ratio,
        req.override_stack,
        req.selected_dlss_neural_version,
        req.neural_model_scale,
        req.nexus222_fg_mode,
        req.nexus222_perf_profile
    )
}

fn write_dgvoodoo_conf(path: &Path) {
    let conf = "[General]\nOutputAPI = d3d11_fl11_0\nFullScreenOutput = default\n\n[DirectX]\nVRAM = 2048\nFiltering = appdriven\ndgVoodooWatermark = false\nFastVideoMemoryAccess = true\n";
    let _ = fs::write(path, conf);
}

fn find_d3d9_for_arch(dgvoodoo_cache: &Path, arch: &str) -> Option<PathBuf> {
    if !dgvoodoo_cache.exists() {
        return None;
    }
    let sub = if arch == "x86" { "x86" } else { "x64" };
    if let Some(arch_dir) = find_subdir_named_recursive(dgvoodoo_cache, sub, 3) {
        if let Some(dll) = find_file_named_recursive(&arch_dir, "d3d9.dll", 1) {
            return Some(dll);
        }
    }
    None
}

fn find_exact_cached_dlss_dll(paths: &AppPaths, version: &str, dll_lower: &str) -> Option<PathBuf> {
    let trimmed = version.trim();
    if trimmed.is_empty() {
        return None;
    }
    let ver_slug = trimmed.replace('.', "_").to_lowercase();
    let ver_lower = trimmed.to_lowercase();
    if let Ok(entries) = fs::read_dir(&paths.dlss_cache_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                let dir_name = p
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if dir_name.contains(&ver_slug) || dir_name.contains(&ver_lower) {
                    if let Some(dll) = find_file_named_recursive(&p, dll_lower, 3) {
                        return Some(dll);
                    }
                }
            }
        }
    }
    None
}

fn find_cached_dlss_dll(paths: &AppPaths, version: &str, dll_lower: &str) -> Option<PathBuf> {
    find_exact_cached_dlss_dll(paths, version, dll_lower)
        .or_else(|| find_file_named_recursive(&paths.dlss_cache_dir, dll_lower, 4))
}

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

fn find_subdir_named_recursive(dir: &Path, target_lower: &str, max_depth: usize) -> Option<PathBuf> {
    if !dir.exists() || !dir.is_dir() {
        return None;
    }
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                if name.to_lowercase() == target_lower {
                    return Some(p);
                }
            }
            if max_depth > 0 {
                if let Some(found) = find_subdir_named_recursive(&p, target_lower, max_depth - 1) {
                    return Some(found);
                }
            }
        }
    }
    None
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let p = entry.path();
        let target = dst.join(entry.file_name());
        if p.is_dir() {
            copy_dir_recursive(&p, &target)?;
        } else {
            fs::copy(&p, &target)?;
        }
    }
    Ok(())
}

fn copy_dir_filtered_track(src: &Path, dst: &Path, rel_prefix: &str, tracked: &mut Vec<String>) {
    let _ = fs::create_dir_all(dst);
    let Ok(entries) = fs::read_dir(src) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let Some(fname) = p.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let next_dst = dst.join(fname);
        let next_rel = format!("{rel_prefix}/{fname}");
        if p.is_dir() {
            copy_dir_filtered_track(&p, &next_dst, &next_rel, tracked);
        } else if fs::copy(&p, &next_dst).is_ok() {
            tracked.push(next_rel);
        }
    }
}

fn remove_empty_dirs_recursive(dir: &Path) {
    if !dir.exists() || !dir.is_dir() {
        return;
    }
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                remove_empty_dirs_recursive(&p);
            }
        }
    }
    if fs::read_dir(dir)
        .map(|mut it| it.next().is_none())
        .unwrap_or(false)
    {
        let _ = fs::remove_dir(dir);
    }
}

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

    fn make_mock_pe_with_version(major: u16, minor: u16, patch: u16, build: u16) -> Vec<u8> {
        let mut buf = vec![0u8; 0x600];
        buf[0] = b'M';
        buf[1] = b'Z';
        let pe_off = 0x80usize;
        buf[0x3C..0x40].copy_from_slice(&(pe_off as u32).to_le_bytes());
        buf[pe_off..pe_off + 4].copy_from_slice(b"PE\0\0");
        buf[pe_off + 4..pe_off + 6].copy_from_slice(&0x8664u16.to_le_bytes());
        buf[pe_off + 6..pe_off + 8].copy_from_slice(&1u16.to_le_bytes()); // 1 section
        buf[pe_off + 20..pe_off + 22].copy_from_slice(&240u16.to_le_bytes());

        let opt = pe_off + 24;
        buf[opt..opt + 2].copy_from_slice(&0x020Bu16.to_le_bytes()); // PE32+
        // DataDirectory[2] (Resource) at opt + 112 + 16
        let rsrc_rva: u32 = 0x1000;
        buf[opt + 112 + 16..opt + 112 + 20].copy_from_slice(&rsrc_rva.to_le_bytes());
        buf[opt + 112 + 20..opt + 112 + 24].copy_from_slice(&0x200u32.to_le_bytes());

        // Section header .rsrc at opt + 240
        let sh = opt + 240;
        let rsrc_raw: usize = 0x400;
        buf[sh..sh + 5].copy_from_slice(b".rsrc");
        buf[sh + 8..sh + 12].copy_from_slice(&0x200u32.to_le_bytes());
        buf[sh + 12..sh + 16].copy_from_slice(&rsrc_rva.to_le_bytes());
        buf[sh + 16..sh + 20].copy_from_slice(&0x200u32.to_le_bytes());
        buf[sh + 20..sh + 24].copy_from_slice(&(rsrc_raw as u32).to_le_bytes());

        // Level 1 directory at rsrc_raw + 0: 1 ID entry (ID=16 RT_VERSION -> offset 0x18)
        buf[rsrc_raw + 14..rsrc_raw + 16].copy_from_slice(&1u16.to_le_bytes());
        buf[rsrc_raw + 16..rsrc_raw + 20].copy_from_slice(&16u32.to_le_bytes());
        buf[rsrc_raw + 20..rsrc_raw + 24].copy_from_slice(&(0x8000_0000 | 0x18u32).to_le_bytes());

        // Level 2 directory at rsrc_raw + 0x18: 1 ID entry (ID=1 -> offset 0x30)
        buf[rsrc_raw + 0x18 + 14..rsrc_raw + 0x18 + 16].copy_from_slice(&1u16.to_le_bytes());
        buf[rsrc_raw + 0x18 + 16..rsrc_raw + 0x18 + 20].copy_from_slice(&1u32.to_le_bytes());
        buf[rsrc_raw + 0x18 + 20..rsrc_raw + 0x18 + 24]
            .copy_from_slice(&(0x8000_0000 | 0x30u32).to_le_bytes());

        // Level 3 directory at rsrc_raw + 0x30: 1 leaf entry (lang=1033 -> data entry at 0x48)
        buf[rsrc_raw + 0x30 + 14..rsrc_raw + 0x30 + 16].copy_from_slice(&1u16.to_le_bytes());
        buf[rsrc_raw + 0x30 + 16..rsrc_raw + 0x30 + 20].copy_from_slice(&1033u32.to_le_bytes());
        buf[rsrc_raw + 0x30 + 20..rsrc_raw + 0x30 + 24].copy_from_slice(&0x48u32.to_le_bytes());

        // IMAGE_RESOURCE_DATA_ENTRY at rsrc_raw + 0x48 -> RVA 0x1060, size 0x60
        let ver_off = rsrc_raw + 0x60;
        buf[rsrc_raw + 0x48..rsrc_raw + 0x4C].copy_from_slice(&(rsrc_rva + 0x60).to_le_bytes());
        buf[rsrc_raw + 0x4C..rsrc_raw + 0x50].copy_from_slice(&0x60u32.to_le_bytes());

        // VS_FIXEDFILEINFO at ver_off + 0x10
        let fi = ver_off + 0x10;
        buf[fi..fi + 4].copy_from_slice(&0xFEEF_04BDu32.to_le_bytes());
        let ms = ((major as u32) << 16) | (minor as u32);
        let ls = ((patch as u32) << 16) | (build as u32);
        buf[fi + 8..fi + 12].copy_from_slice(&ms.to_le_bytes());
        buf[fi + 12..fi + 16].copy_from_slice(&ls.to_le_bytes());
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
        let dlss_swap_backups_dir = backups_dir.join("dlss_dll_swaps");
        let artwork_dir = data_dir.join("artwork");
        let tools_dir = data_dir.join("tools");
        let state_file = data_dir.join("ngx_state.json");

        for d in [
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
                dlss_swap_backups_dir,
                artwork_dir,
                tools_dir,
                state_file,
            },
        )
    }

    #[test]
    fn dlss5_64bit_install_verifies_on_disk_and_uninstall_restores_original_dll_byte_for_byte() {
        let (tmp, paths) = setup_test_paths("x64_renodx");

        let sr_dir = paths.dlss_cache_dir.join("dlss_310_9_1_0");
        fs::create_dir_all(&sr_dir).unwrap();
        fs::write(sr_dir.join("nvngx_dlss.dll"), b"UPGRADED_DLSS_310_9_1_0").unwrap();

        let nr_dir = paths.dlss_cache_dir.join("dlss5_nr_5_1_0");
        fs::create_dir_all(&nr_dir).unwrap();
        fs::write(nr_dir.join("nvngx_dlssnr.dll"), b"DLSS5_NEURAL_RUNTIME_BYTES").unwrap();

        let reshade_dir = paths.deps_cache_dir.join("reshade_addon");
        fs::create_dir_all(&reshade_dir).unwrap();
        fs::write(reshade_dir.join("ReShade64.dll"), make_mock_pe_bytes(0x8664)).unwrap();

        let renodx_dir = paths.deps_cache_dir.join("renodx");
        fs::create_dir_all(&renodx_dir).unwrap();
        fs::write(renodx_dir.join("renodx-dlss5.addon64"), b"RENODX_DLSS5_ADDON").unwrap();

        let game_dir = tmp.join("Cyberpunk2077");
        fs::create_dir_all(&game_dir).unwrap();
        fs::write(game_dir.join("Cyberpunk2077.exe"), make_mock_pe_bytes(0x8664)).unwrap();
        let original_bytes = b"ORIGINAL_VANILLA_GAME_DLSS_BYTES";
        fs::write(game_dir.join("nvngx_dlss.dll"), original_bytes).unwrap();

        let req = InstallDlss5Request {
            game_id: "game_cyberpunk_2077".to_string(),
            game_title: "Cyberpunk 2077".to_string(),
            install_path: game_dir.to_string_lossy().to_string(),
            executable: "Cyberpunk2077.exe".to_string(),
            api: "DX12".to_string(),
            override_stack: "renodx".to_string(),
            selected_dlss_sr_version: "310.9.1.0".to_string(),
            selected_dlss_neural_version: "5.1.0.2".to_string(),
            upscaler_mode: "DLSS Quality".to_string(),
            neural_model_scale: 85,
            nexus222_fg_mode: "off".to_string(),
            nexus222_perf_profile: "Balanced Pacing".to_string(),
            auto_download_missing: false,
        };

        let install_res = install_dlss5_to_game_dir(&paths, &req).unwrap();
        assert!(install_res.success);
        assert_eq!(
            install_res.inspection.as_ref().unwrap().install_status,
            "verified"
        );
        assert!(game_dir.join("dxgi.dll").exists());
        assert!(game_dir.join("renodx-dlss5.addon64").exists());
        assert!(game_dir.join("nvngx_dlssnr.dll").exists());
        assert!(game_dir.join("ReShade.ini").exists());
        assert_eq!(
            fs::read(game_dir.join("nvngx_dlss.dll")).unwrap(),
            b"UPGRADED_DLSS_310_9_1_0"
        );

        let uninst_res =
            uninstall_dlss5_from_game_dir(&paths, &req.game_id, &req.install_path, &req.executable)
                .unwrap();
        assert!(uninst_res.success);
        assert_eq!(
            fs::read(game_dir.join("nvngx_dlss.dll")).unwrap(),
            original_bytes
        );
        assert!(!game_dir.join("dxgi.dll").exists());
        assert!(!game_dir.join("renodx-dlss5.addon64").exists());
        assert!(!game_dir.join("nvngx_dlssnr.dll").exists());
        assert!(!game_dir.join(MANIFEST_FILE).exists());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn dlss5_32bit_game_deploys_32bit_proxy_and_host64_neural_companion_and_cleans_up() {
        let (tmp, paths) = setup_test_paths("x86_bioshock2");

        let sr_dir = paths.dlss_cache_dir.join("dlss_310_9_1_0");
        fs::create_dir_all(&sr_dir).unwrap();
        fs::write(sr_dir.join("nvngx_dlss.dll"), b"DLSS_SR_64").unwrap();

        let nr_dir = paths.dlss_cache_dir.join("dlss5_nr_5_1_0");
        fs::create_dir_all(&nr_dir).unwrap();
        fs::write(nr_dir.join("nvngx_dlssnr.dll"), b"DLSS5_NR_64").unwrap();

        let reshade_dir = paths.deps_cache_dir.join("reshade_addon");
        fs::create_dir_all(reshade_dir.join("Shaders")).unwrap();
        fs::write(reshade_dir.join("ReShade32.dll"), make_mock_pe_bytes(0x014C)).unwrap();
        fs::write(reshade_dir.join("ReShade64.dll"), make_mock_pe_bytes(0x8664)).unwrap();
        fs::write(reshade_dir.join("Shaders").join("ReShade.fxh"), b"// fxh").unwrap();

        let feeder_dir = paths.deps_cache_dir.join("dlss5_feeder");
        fs::create_dir_all(feeder_dir.join("host64")).unwrap();
        fs::create_dir_all(feeder_dir.join("reshade-shaders").join("Shaders")).unwrap();
        fs::write(feeder_dir.join("dlss5-feed.addon32"), b"ADDON32").unwrap();
        fs::write(feeder_dir.join("dlss5-feed.addon64"), b"ADDON64").unwrap();
        fs::write(feeder_dir.join("host64").join("dlss5-feed-host64.exe"), make_mock_pe_bytes(0x8664)).unwrap();
        fs::write(
            feeder_dir.join("reshade-shaders").join("Shaders").join("DLSS5_Feed.fx"),
            b"technique DLSS5_Feed {}",
        )
        .unwrap();

        let opti_dir = paths.deps_cache_dir.join("optiscaler");
        fs::create_dir_all(&opti_dir).unwrap();
        fs::write(opti_dir.join("OptiScaler.dll"), make_mock_pe_bytes(0x8664)).unwrap();

        let game_dir = tmp.join("BioShock 2 Remastered").join("Build").join("Final");
        fs::create_dir_all(&game_dir).unwrap();
        fs::write(game_dir.join("Bioshock2HD.exe"), make_mock_pe_bytes(0x014C)).unwrap();
        fs::write(game_dir.join("bink2w32.dll"), b"BINK32").unwrap();

        fs::write(game_dir.join(MANIFEST_FILE), r#"{"stagedFiles":["OptiScaler.ini"]}"#).unwrap();
        let broken_check = inspect_game_dlss5_on_disk(
            &paths,
            "game_bioshock_2",
            &game_dir.to_string_lossy(),
            "Bioshock2HD.exe",
        );
        assert_eq!(broken_check.exe_architecture, "x86");
        assert_eq!(broken_check.install_status, "incomplete");
        assert!(!broken_check.installed);

        let req = InstallDlss5Request {
            game_id: "game_bioshock_2".to_string(),
            game_title: "BioShock 2 Remastered".to_string(),
            install_path: game_dir.to_string_lossy().to_string(),
            executable: "Bioshock2HD.exe".to_string(),
            api: "DX11".to_string(),
            override_stack: "optiscaler_dx12_bridge".to_string(),
            selected_dlss_sr_version: "310.9.1.0".to_string(),
            selected_dlss_neural_version: "5.1.0.2".to_string(),
            upscaler_mode: "DLSS Quality".to_string(),
            neural_model_scale: 85,
            nexus222_fg_mode: "off".to_string(),
            nexus222_perf_profile: "Balanced Pacing".to_string(),
            auto_download_missing: false,
        };

        let res = install_dlss5_to_game_dir(&paths, &req).unwrap();
        assert!(res.success);
        let insp = res.inspection.unwrap();
        assert_eq!(insp.install_status, "verified");
        assert_eq!(insp.exe_architecture, "x86");
        assert!(game_dir.join("dxgi.dll").is_file());
        assert_eq!(
            inspect_pe_executable(&game_dir.join("dxgi.dll")).architecture,
            "x86"
        );
        assert!(game_dir.join("dlss5-feed.addon32").is_file());
        assert!(game_dir.join("ReShadePreset.ini").is_file());
        assert!(game_dir.join("host64").join("dlss5-feed-host64.exe").is_file());
        assert!(game_dir.join("host64").join("nvngx_dlssnr.dll").is_file());
        assert!(game_dir.join("host64").join("winmm.dll").is_file());

        let uninst =
            uninstall_dlss5_from_game_dir(&paths, &req.game_id, &req.install_path, &req.executable)
                .unwrap();
        assert!(uninst.success);
        assert!(!game_dir.join("dxgi.dll").exists());
        assert!(!game_dir.join("host64").exists());
        assert!(game_dir.join("bink2w32.dll").exists());
        assert!(game_dir.join("Bioshock2HD.exe").exists());

        let _ = fs::remove_dir_all(&tmp);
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
        );
        assert!(check.installed);
        assert_eq!(check.install_status, "external_detected");
        assert_eq!(check.mod_loaded_status, "not_verified");
        assert_eq!(check.neural_verified_status, "not_verified");

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn detects_post_update_file_changes_and_verifies_fresh_vs_stale_runtime_logs() {
        let (tmp, paths) = setup_test_paths("drift_and_logs");

        let sr_dir = paths.dlss_cache_dir.join("dlss_310_9_1_0");
        fs::create_dir_all(&sr_dir).unwrap();
        fs::write(sr_dir.join("nvngx_dlss.dll"), b"DLSS_SR_STAGE_BYTES").unwrap();

        let nr_dir = paths.dlss_cache_dir.join("dlss5_nr_5_1_0");
        fs::create_dir_all(&nr_dir).unwrap();
        fs::write(nr_dir.join("nvngx_dlssnr.dll"), b"DLSS5_NR_STAGE_BYTES").unwrap();

        let reshade_dir = paths.deps_cache_dir.join("reshade_addon");
        fs::create_dir_all(&reshade_dir).unwrap();
        fs::write(reshade_dir.join("ReShade64.dll"), make_mock_pe_bytes(0x8664)).unwrap();

        let renodx_dir = paths.deps_cache_dir.join("renodx");
        fs::create_dir_all(&renodx_dir).unwrap();
        fs::write(renodx_dir.join("renodx-dlss5.addon64"), b"RENODX_STAGE_BYTES").unwrap();

        let game_dir = tmp.join("Control");
        fs::create_dir_all(&game_dir).unwrap();
        fs::write(game_dir.join("Control_DX12.exe"), make_mock_pe_bytes(0x8664)).unwrap();
        fs::write(game_dir.join("nvngx_dlss.dll"), b"VANILLA_DLSS_BYTES").unwrap();

        fs::write(
            game_dir.join("ReShade.log"),
            b"ReShade 6.3.3 initialized\nLoaded addon renodx-dlss5.addon64\nnvngx_dlssnr initialized\n",
        )
        .unwrap();

        let req = InstallDlss5Request {
            game_id: "game_control".to_string(),
            game_title: "Control".to_string(),
            install_path: game_dir.to_string_lossy().to_string(),
            executable: "Control_DX12.exe".to_string(),
            api: "DX12".to_string(),
            override_stack: "renodx".to_string(),
            selected_dlss_sr_version: "310.9.1.0".to_string(),
            selected_dlss_neural_version: "5.1.0.2".to_string(),
            upscaler_mode: "DLSS Quality".to_string(),
            neural_model_scale: 85,
            nexus222_fg_mode: "off".to_string(),
            nexus222_perf_profile: "Balanced Pacing".to_string(),
            auto_download_missing: false,
        };

        let install_res = install_dlss5_to_game_dir(&paths, &req).unwrap();
        let post_install = install_res.inspection.unwrap();
        assert_eq!(post_install.install_status, "verified");
        assert_eq!(post_install.mod_loaded_status, "not_verified");
        assert_eq!(post_install.neural_verified_status, "not_verified");

        std::thread::sleep(std::time::Duration::from_millis(25));
        record_game_launch_in_manifest(&game_dir);
        fs::write(
            game_dir.join("ReShade.log"),
            b"ReShade 6.3.3 initialized\nLoaded addon renodx-dlss5.addon64\nnvngx_dlssnr runtime initialized (0 errors)\n",
        )
        .unwrap();

        let verified_runtime = inspect_game_dlss5_on_disk(
            &paths,
            &req.game_id,
            &req.install_path,
            &req.executable,
        );
        assert_eq!(verified_runtime.install_status, "verified");
        assert_eq!(verified_runtime.mod_loaded_status, "loaded");
        assert_eq!(verified_runtime.neural_verified_status, "verified");

        // Error line must override earlier neural line
        std::thread::sleep(std::time::Duration::from_millis(25));
        fs::write(
            game_dir.join("ReShade.log"),
            b"ReShade 6.3.3 initialized\nnvngx_dlssnr initialized\nnvngx_dlssnr failed to bind depth buffer\n",
        )
        .unwrap();
        let err_runtime = inspect_game_dlss5_on_disk(
            &paths,
            &req.game_id,
            &req.install_path,
            &req.executable,
        );
        assert_eq!(err_runtime.neural_verified_status, "error");

        // Restore clean state before drift check
        std::thread::sleep(std::time::Duration::from_millis(25));
        fs::write(game_dir.join("ReShade.log"), b"ReShade 6.3.3 initialized\nnvngx_dlssnr runtime initialized\n").unwrap();

        fs::write(game_dir.join("nvngx_dlss.dll"), b"UPDATED_GAME_DLSS_DLL").unwrap();
        fs::remove_file(game_dir.join("renodx-dlss5.addon64")).unwrap();

        let drift_check = inspect_game_dlss5_on_disk(
            &paths,
            &req.game_id,
            &req.install_path,
            &req.executable,
        );
        assert_eq!(drift_check.install_status, "files_changed");
        assert!(!drift_check.installed);
        assert_eq!(drift_check.changed_files, vec!["nvngx_dlss.dll".to_string()]);
        assert_eq!(
            drift_check.missing_files,
            vec!["renodx-dlss5.addon64".to_string()]
        );
        assert!(!drift_check.summary.to_lowercase().contains("steam update"));
        assert_eq!(drift_check.mod_loaded_status, "not_verified");
        assert_eq!(drift_check.neural_verified_status, "not_verified");

        let repair_res = install_dlss5_to_game_dir(&paths, &req).unwrap();
        assert_eq!(
            repair_res.inspection.unwrap().install_status,
            "verified"
        );
        assert!(paths
            .backups_dir
            .join(slugify(&req.game_id))
            .join("pre_repair_modified")
            .join("nvngx_dlss.dll")
            .is_file());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn reads_pe_fixedfileinfo_version_and_performs_standalone_dlss_swap_and_restore() {
        let (tmp, paths) = setup_test_paths("pe_ver_swap");

        let sr_dir = paths.dlss_cache_dir.join("dlss_sr_310_9_1_0");
        fs::create_dir_all(&sr_dir).unwrap();
        let upgraded_dll = make_mock_pe_with_version(310, 9, 1, 0);
        fs::write(sr_dir.join("nvngx_dlss.dll"), &upgraded_dll).unwrap();

        let game_dir = tmp.join("HorizonZeroDawn");
        fs::create_dir_all(&game_dir).unwrap();
        fs::write(game_dir.join("HorizonZeroDawn.exe"), make_mock_pe_bytes(0x8664)).unwrap();
        let original_dll = make_mock_pe_with_version(3, 5, 10, 0);
        fs::write(game_dir.join("nvngx_dlss.dll"), &original_dll).unwrap();

        assert_eq!(
            read_pe_file_version(&game_dir.join("nvngx_dlss.dll")).as_deref(),
            Some("3.5.10.0")
        );

        let initial_vers =
            inspect_game_dlss_versions(&paths, "game_hzd", &game_dir.to_string_lossy()).unwrap();
        assert_eq!(initial_vers.sr_version.as_deref(), Some("3.5.10.0"));
        assert!(!initial_vers.has_swapped_backup);

        let swap_res = swap_game_dlss_dlls(
            &paths,
            "game_hzd",
            &game_dir.to_string_lossy(),
            "HorizonZeroDawn.exe",
            Some("310.9.1.0"),
            None,
            None,
        )
        .unwrap();
        assert!(swap_res.success);
        assert_eq!(swap_res.versions.sr_version.as_deref(), Some("310.9.1.0"));
        assert!(swap_res.versions.has_swapped_backup);

        let restore_res = restore_game_dlss_dlls(
            &paths,
            "game_hzd",
            &game_dir.to_string_lossy(),
            "HorizonZeroDawn.exe",
        )
        .unwrap();
        assert!(restore_res.success);
        assert_eq!(restore_res.versions.sr_version.as_deref(), Some("3.5.10.0"));
        assert!(!restore_res.versions.has_swapped_backup);

        let _ = fs::remove_dir_all(&tmp);
    }
}
