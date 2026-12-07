use crate::models::{
    AppReleaseUpdateInfo, AppUpdateActionResult, DownloadAssetResult, GithubDlssReleaseItem,
};
use crate::storage::AppPaths;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::Duration;

const USER_AGENT: &str = concat!(
    "ngx-inspector/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/ARS-Nova401/ngx-inspector)"
);

fn http_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(10))
            .timeout_read(Duration::from_secs(30))
            .timeout(Duration::from_secs(180))
            .build()
    })
}

pub fn fetch_nvidia_dlss_releases() -> Result<Vec<GithubDlssReleaseItem>, String> {
    let url = "https://api.github.com/repos/NVIDIA/DLSS/releases?per_page=10";
    let resp = http_agent()
        .get(url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("GitHub API request failed for NVIDIA/DLSS: {e}"))?;

    let releases: Vec<serde_json::Value> = resp
        .into_json()
        .map_err(|e| format!("Failed parsing NVIDIA/DLSS JSON: {e}"))?;

    let mut out = Vec::new();
    for rel in releases {
        let tag = rel
            .get("tag_name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if tag.is_empty() {
            continue;
        }

        let clean_ver = tag.trim_start_matches(['v', 'V']).to_string();
        let normalized_ver = if clean_ver.split('.').count() == 3 {
            format!("{clean_ver}.0")
        } else {
            clean_ver.clone()
        };

        let published = rel
            .get("published_at")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .chars()
            .take(10)
            .collect::<String>();

        let html_url = rel
            .get("html_url")
            .and_then(|v| v.as_str())
            .unwrap_or("https://github.com/NVIDIA/DLSS/releases")
            .to_string();

        // Prefer exact Windows x64 nvngx_dlss.dll release asset if present, otherwise use the tag's raw rel DLL.
        let mut direct_win_dll = format!(
            "https://raw.githubusercontent.com/NVIDIA/DLSS/{tag}/lib/Windows_x86_64/rel/nvngx_dlss.dll"
        );
        let mut size_mb = "58.9 MB".to_string();
        if let Some((asset_url, _, asset_bytes)) =
            pick_dlss_release_asset(&rel, "nvngx_dlss.dll", true)
        {
            direct_win_dll = asset_url;
            if asset_bytes > 0 {
                size_mb = format!("{:.1} MB", (asset_bytes as f64) / (1024.0 * 1024.0));
            }
        }

        let name_str = rel
            .get("name")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&tag);

        out.push(GithubDlssReleaseItem {
            id: format!("dlss_gh_{}", normalized_ver.replace('.', "_")),
            version: normalized_ver,
            release_date: if published.is_empty() {
                "Latest".to_string()
            } else {
                published
            },
            release_url: html_url,
            download_url: direct_win_dll,
            asset_name: "nvngx_dlss.dll".to_string(),
            size_mb,
            notes: format!("Official Windows x64 NGX DLL ({name_str}) from NVIDIA/DLSS."),
        });
    }

    Ok(out)
}

fn pick_dlss_release_asset(
    rel: &serde_json::Value,
    expected_dll: &str,
    exact_dll_only: bool,
) -> Option<(String, bool, u64)> {
    let assets = rel.get("assets")?.as_array()?;
    let expected_lower = expected_dll.to_ascii_lowercase();
    let family_token = match expected_lower.as_str() {
        "nvngx_dlssg.dll" => "dlssg",
        "nvngx_dlssd.dll" => "dlssd",
        _ => "dlss",
    };

    let mut best: Option<(i32, String, bool, u64)> = None;
    for asset in assets {
        let name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let dl = asset
            .get("browser_download_url")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if name.is_empty() || dl.is_empty() {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        if lower.contains("linux")
            || lower.contains("macos")
            || lower.contains("darwin")
            || lower.contains("arm64")
            || lower.contains("dbg")
        {
            continue;
        }
        if lower == expected_lower {
            let size = asset.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
            return Some((dl.to_string(), false, size));
        }
        if !exact_dll_only && lower.ends_with(".zip") {
            let size = asset.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
            let mut score = 50;
            if lower.contains(family_token) {
                score += 30;
            }
            if family_token == "dlss" && (lower.contains("dlssg") || lower.contains("dlssd")) {
                score -= 20;
            }
            if lower.contains("win") || lower.contains("x64") || lower.contains("sdk") {
                score += 10;
            }
            if best.as_ref().map(|(s, _, _, _)| score > *s).unwrap_or(true) {
                best = Some((score, dl.to_string(), true, size));
            }
        }
    }
    best.map(|(_, url, is_zip, size)| (url, is_zip, size))
}

fn try_fetch_dlss_from_release(
    rel: &serde_json::Value,
    target_dir: &Path,
    expected_dll: &str,
) -> Option<DownloadAssetResult> {
    let tag = rel
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("latest")
        .to_string();

    if let Some((asset_url, is_zip, _)) = pick_dlss_release_asset(rel, expected_dll, false) {
        if !is_zip {
            let out_path = target_dir.join(expected_dll);
            if download_file_checked(&asset_url, &out_path, true).is_ok() {
                return Some(DownloadAssetResult {
                    success: true,
                    tag: tag.clone(),
                    cached_path: target_dir.to_string_lossy().to_string(),
                    file_count: 1,
                    files: vec![expected_dll.to_string()],
                    message: format!(
                        "Downloaded official Windows x64 {expected_dll} ({tag}) into {}",
                        target_dir.display()
                    ),
                });
            }
        } else if let Ok(files) =
            download_and_extract_url(&asset_url, target_dir, Some(expected_dll), None)
        {
            if target_dir.join(expected_dll).exists() && !files.is_empty() {
                return Some(DownloadAssetResult {
                    success: true,
                    tag: tag.clone(),
                    cached_path: target_dir.to_string_lossy().to_string(),
                    file_count: files.len(),
                    files,
                    message: format!(
                        "Extracted official Windows x64 {expected_dll} ({tag}) into {}",
                        target_dir.display()
                    ),
                });
            }
        }
    }

    let raw_dll_url = format!(
        "https://raw.githubusercontent.com/NVIDIA/DLSS/{tag}/lib/Windows_x86_64/rel/{expected_dll}"
    );
    let out_dll = target_dir.join(expected_dll);
    if download_file_checked(&raw_dll_url, &out_dll, true).is_ok() {
        return Some(DownloadAssetResult {
            success: true,
            tag: tag.clone(),
            cached_path: target_dir.to_string_lossy().to_string(),
            file_count: 1,
            files: vec![expected_dll.to_string()],
            message: format!(
                "Downloaded official Windows x64 {expected_dll} ({tag}) into {}",
                target_dir.display()
            ),
        });
    }

    None
}

pub fn download_dlss_to_cache(
    paths: &AppPaths,
    version_id: &str,
    version: &str,
    download_url: &str,
) -> Result<DownloadAssetResult, String> {
    let id_lower = version_id.to_lowercase();
    let url_lower = download_url.to_lowercase();

    // 1. DLSS 5 Neural Rendering Runtime (nvngx_dlssnr.dll)
    if id_lower.contains("dlss5_nr")
        || id_lower.contains("neural")
        || url_lower.contains("dlssnr")
    {
        return download_dlssnr_runtime(paths, version_id);
    }

    let target_dir = paths.dlss_cache_dir.join(sanitize_segment(version_id));
    fs::create_dir_all(&target_dir)
        .map_err(|e| format!("Failed creating DLSS cache folder: {e}"))?;

    let expected_dll = if id_lower.contains("dlss_fg")
        || id_lower.contains("dlssg")
        || url_lower.contains("dlssg")
    {
        "nvngx_dlssg.dll"
    } else if id_lower.contains("dlss_rr")
        || id_lower.contains("dlssd")
        || url_lower.contains("dlssd")
    {
        "nvngx_dlssd.dll"
    } else {
        "nvngx_dlss.dll"
    };

    // If caller passed a direct .dll or .zip/.archive URL (and not Linux), try downloading exact family DLL directly first
    if !download_url.trim().is_empty() && !url_lower.contains("linux") {
        let clean_url_lower = url_lower.split('?').next().unwrap_or(&url_lower);
        if clean_url_lower.ends_with(".dll") {
            let out_path = target_dir.join(expected_dll);
            if download_file_checked(download_url.trim(), &out_path, true).is_ok() {
                return Ok(DownloadAssetResult {
                    success: true,
                    tag: format!("v{}", version.trim_start_matches(['v', 'V'])),
                    cached_path: target_dir.to_string_lossy().to_string(),
                    file_count: 1,
                    files: vec![expected_dll.to_string()],
                    message: format!(
                        "Downloaded official Windows x64 {expected_dll} (v{version}) into {}",
                        target_dir.display()
                    ),
                });
            }
        } else if clean_url_lower.ends_with(".zip") || clean_url_lower.contains("/archive/") {
            if let Ok(files) =
                download_and_extract_url(download_url.trim(), &target_dir, Some(expected_dll), None)
            {
                if target_dir.join(expected_dll).exists() && !files.is_empty() {
                    return Ok(DownloadAssetResult {
                        success: true,
                        tag: format!("v{}", version.trim_start_matches(['v', 'V'])),
                        cached_path: target_dir.to_string_lossy().to_string(),
                        file_count: files.len(),
                        files,
                        message: format!(
                            "Extracted official Windows x64 {expected_dll} (v{version}) into {}",
                            target_dir.display()
                        ),
                    });
                }
            }
        }
    }

    // Build exact version tag candidates first
    let clean_ver = version.trim().trim_start_matches(['v', 'V']).to_string();
    let short_ver = clean_ver.strip_suffix(".0").unwrap_or(&clean_ver).to_string();
    let allow_latest_fallback = download_url.trim().is_empty() && (clean_ver.is_empty() || clean_ver.eq_ignore_ascii_case("latest"))
        || !download_url.trim().is_empty();

    let mut exact_tags = Vec::new();
    for candidate in [
        format!("v{short_ver}"),
        format!("v{clean_ver}"),
        short_ver.clone(),
        clean_ver.clone(),
    ] {
        if !candidate.is_empty() && candidate != "v" && !exact_tags.contains(&candidate) {
            exact_tags.push(candidate);
        }
    }

    // Query NVIDIA/DLSS releases for exact release & asset match (preferring exact tag first)
    if let Ok(resp) = http_agent()
        .get("https://api.github.com/repos/NVIDIA/DLSS/releases?per_page=20")
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .call()
    {
        if let Ok(releases) = resp.into_json::<Vec<serde_json::Value>>() {
            for rel in &releases {
                let tag = rel.get("tag_name").and_then(|v| v.as_str()).unwrap_or("").trim();
                let rel_norm = tag.trim_start_matches(['v', 'V']);
                let matches_exact = exact_tags.iter().any(|t| t.eq_ignore_ascii_case(tag))
                    || (!short_ver.is_empty()
                        && (rel_norm.eq_ignore_ascii_case(&short_ver)
                            || rel_norm.eq_ignore_ascii_case(&clean_ver)));
                if matches_exact {
                    if let Some(res) = try_fetch_dlss_from_release(rel, &target_dir, expected_dll) {
                        return Ok(res);
                    }
                }
            }

            if allow_latest_fallback {
                for rel in &releases {
                    if let Some(res) = try_fetch_dlss_from_release(rel, &target_dir, expected_dll) {
                        return Ok(res);
                    }
                }
            }
        }
    }

    // Try direct raw branch paths for exact candidate tags on NVIDIA/DLSS
    let out_dll = target_dir.join(expected_dll);
    for tag in &exact_tags {
        let raw_dll_url = format!(
            "https://raw.githubusercontent.com/NVIDIA/DLSS/{tag}/lib/Windows_x86_64/rel/{expected_dll}"
        );
        if download_file_checked(&raw_dll_url, &out_dll, true).is_ok() {
            return Ok(DownloadAssetResult {
                success: true,
                tag: tag.clone(),
                cached_path: target_dir.to_string_lossy().to_string(),
                file_count: 1,
                files: vec![expected_dll.to_string()],
                message: format!(
                    "Downloaded official Windows x64 {expected_dll} ({tag}) into {}",
                    target_dir.display()
                ),
            });
        }
    }

    // For DLSS-FG (nvngx_dlssg.dll) and DLSS-RR (nvngx_dlssd.dll), also check official NVIDIA Streamline SDK releases
    if expected_dll == "nvngx_dlssg.dll" || expected_dll == "nvngx_dlssd.dll" {
        if let Ok(resp) = http_agent()
            .get("https://api.github.com/repos/NVIDIAGameWorks/Streamline/releases?per_page=10")
            .set("User-Agent", USER_AGENT)
            .set("Accept", "application/vnd.github+json")
            .call()
        {
            if let Ok(releases) = resp.into_json::<Vec<serde_json::Value>>() {
                for rel in &releases {
                    let tag = rel.get("tag_name").and_then(|v| v.as_str()).unwrap_or("").trim();
                    let rel_norm = tag.trim_start_matches(['v', 'V']);
                    let matches_exact = exact_tags.iter().any(|t| t.eq_ignore_ascii_case(tag))
                        || (!short_ver.is_empty()
                            && (rel_norm.eq_ignore_ascii_case(&short_ver)
                                || rel_norm.eq_ignore_ascii_case(&clean_ver)));
                    if matches_exact || allow_latest_fallback {
                        if let Some((asset_url, is_zip, _)) =
                            pick_dlss_release_asset(rel, expected_dll, false)
                        {
                            if !is_zip && download_file_checked(&asset_url, &out_dll, true).is_ok() {
                                return Ok(DownloadAssetResult {
                                    success: true,
                                    tag: tag.to_string(),
                                    cached_path: target_dir.to_string_lossy().to_string(),
                                    file_count: 1,
                                    files: vec![expected_dll.to_string()],
                                    message: format!(
                                        "Downloaded {expected_dll} ({tag}) from NVIDIA Streamline into {}",
                                        target_dir.display()
                                    ),
                                });
                            } else if is_zip {
                                if let Ok(files) = download_and_extract_url(
                                    &asset_url,
                                    &target_dir,
                                    Some(expected_dll),
                                    None,
                                ) {
                                    if target_dir.join(expected_dll).exists() && !files.is_empty() {
                                        return Ok(DownloadAssetResult {
                                            success: true,
                                            tag: tag.to_string(),
                                            cached_path: target_dir.to_string_lossy().to_string(),
                                            file_count: files.len(),
                                            files,
                                            message: format!(
                                                "Extracted {expected_dll} ({tag}) from NVIDIA Streamline into {}",
                                                target_dir.display()
                                            ),
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if allow_latest_fallback {
        let mut fallback_tags = Vec::new();
        if let Ok(latest_tag) = resolve_latest_github_tag("NVIDIA/DLSS") {
            fallback_tags.push(latest_tag);
        }
        if !fallback_tags.iter().any(|t| t == "v310.9.16") {
            fallback_tags.push("v310.9.16".to_string());
        }
        for tag in &fallback_tags {
            let raw_dll_url = format!(
                "https://raw.githubusercontent.com/NVIDIA/DLSS/{tag}/lib/Windows_x86_64/rel/{expected_dll}"
            );
            if download_file_checked(&raw_dll_url, &out_dll, true).is_ok() {
                return Ok(DownloadAssetResult {
                    success: true,
                    tag: tag.clone(),
                    cached_path: target_dir.to_string_lossy().to_string(),
                    file_count: 1,
                    files: vec![expected_dll.to_string()],
                    message: format!(
                        "Downloaded official Windows x64 {expected_dll} ({tag}) into {}",
                        target_dir.display()
                    ),
                });
            }
        }

        let fallback_zip = "https://github.com/NVIDIA/DLSS/releases/download/v310.9.16/ngx_dlss_demo_windows.zip";
        let files = download_and_extract_url(fallback_zip, &target_dir, Some(expected_dll), None)?;
        if target_dir.join(expected_dll).exists() && !files.is_empty() {
            return Ok(DownloadAssetResult {
                success: true,
                tag: format!("v{clean_ver}"),
                cached_path: target_dir.to_string_lossy().to_string(),
                file_count: files.len(),
                files,
                message: format!(
                    "Downloaded {expected_dll} v{version} into {}",
                    target_dir.to_string_lossy()
                ),
            });
        }
    }

    Err(format!(
        "Failed locating Windows x64 {expected_dll} (v{version}) in upstream NVIDIA releases."
    ))
}

pub fn download_dlssnr_runtime(
    paths: &AppPaths,
    version_id: &str,
) -> Result<DownloadAssetResult, String> {
    let target_dir = paths.dlss_cache_dir.join(sanitize_segment(version_id));
    fs::create_dir_all(&target_dir)
        .map_err(|e| format!("Failed creating DLSS 5 Neural cache folder: {e}"))?;

    let (tag, zip_url) = resolve_rhi_repo_asset("dlssnr-")
        .unwrap_or_else(|| {
            (
                "dlssnr-310.9.16-nvidia".to_string(),
                "https://github.com/RankFTW/rhi-repo/releases/download/dlssnr-310.9.16-nvidia/nvngx_dlssnr_310.9.16-nvidia.zip".to_string(),
            )
        });

    let files = download_and_extract_url(&zip_url, &target_dir, Some("nvngx_dlssnr"), None)?;
    if !target_dir.join("nvngx_dlssnr.dll").exists() {
        return Err("Upstream archive did not contain nvngx_dlssnr.dll.".to_string());
    }

    Ok(DownloadAssetResult {
        success: true,
        tag: tag.clone(),
        cached_path: target_dir.to_string_lossy().to_string(),
        file_count: files.len(),
        files,
        message: format!(
            "Fetched DLSS 5 Neural Rendering runtime ({tag}) into {}",
            target_dir.display()
        ),
    })
}

pub fn sync_and_download_github_repo(
    paths: &AppPaths,
    dep_id: &str,
    github_repo: &str,
    install_into_tools: bool,
) -> Result<DownloadAssetResult, String> {
    match dep_id {
        "nvidia_dlss_sdk" => sync_nvidia_dlss_sdk(paths),
        "reshade_addon" => sync_reshade_addon_and_headers(paths),
        "optiscaler" => sync_optiscaler_nr(paths),
        "dlss5_feeder" => sync_dlss5_feeder(paths),
        "renodx" => sync_renodx_dlss5(paths),
        "lumenite_fx" => sync_lumenite_fx(paths),
        "dgvoodoo2" => sync_dgvoodoo2(paths),
        _ => sync_generic_github_release(paths, dep_id, github_repo, install_into_tools),
    }
}

fn sync_nvidia_dlss_sdk(paths: &AppPaths) -> Result<DownloadAssetResult, String> {
    let dep_dir = paths.deps_cache_dir.join("nvidia_dlss_sdk");
    fs::create_dir_all(&dep_dir)
        .map_err(|e| format!("Failed creating nvidia_dlss_sdk cache: {e}"))?;

    let tag = resolve_latest_github_tag("NVIDIA/DLSS").unwrap_or_else(|_| "v310.9.16".to_string());
    let mut fetched = Vec::new();

    for dll_name in ["nvngx_dlss.dll", "nvngx_dlssg.dll"] {
        let url = format!(
            "https://raw.githubusercontent.com/NVIDIA/DLSS/{tag}/lib/Windows_x86_64/rel/{dll_name}"
        );
        let dst = dep_dir.join(dll_name);
        if download_file_checked(&url, &dst, true).is_ok() {
            fetched.push(dll_name.to_string());
        }
    }

    if !dep_dir.join("nvngx_dlss.dll").exists() {
        let fallback_url = "https://raw.githubusercontent.com/NVIDIA/DLSS/v310.9.16/lib/Windows_x86_64/rel/nvngx_dlss.dll";
        download_file_checked(fallback_url, &dep_dir.join("nvngx_dlss.dll"), true)?;
        fetched.push("nvngx_dlss.dll".to_string());
    }

    // Mirror nvngx_dlss.dll into dlss_cache_dir/dlss_sr_310_9_1 so catalog lookups succeed immediately
    let sr_cache = paths.dlss_cache_dir.join("dlss_sr_310_9_1");
    let _ = fs::create_dir_all(&sr_cache);
    let _ = fs::copy(
        dep_dir.join("nvngx_dlss.dll"),
        sr_cache.join("nvngx_dlss.dll"),
    );

    Ok(DownloadAssetResult {
        success: true,
        tag: tag.clone(),
        cached_path: dep_dir.to_string_lossy().to_string(),
        file_count: fetched.len(),
        files: fetched,
        message: format!(
            "Fetched official Windows x64 NVIDIA DLSS binaries ({tag}) into {}",
            dep_dir.display()
        ),
    })
}

fn sync_reshade_addon_and_headers(paths: &AppPaths) -> Result<DownloadAssetResult, String> {
    let dep_dir = paths.deps_cache_dir.join("reshade_addon");
    fs::create_dir_all(&dep_dir)
        .map_err(|e| format!("Failed creating reshade_addon cache: {e}"))?;

    let latest_tag = resolve_latest_tag_from_tags_api("crosire/reshade")
        .unwrap_or_else(|| "v6.8.0".to_string());
    let ver_clean = latest_tag.trim_start_matches(['v', 'V']).to_string();

    let candidate_urls = [
        format!("https://reshade.me/downloads/ReShade_Setup_{ver_clean}_Addon.exe"),
        "https://reshade.me/downloads/ReShade_Setup_6.8.0_Addon.exe".to_string(),
    ];

    let mut extracted = Vec::new();
    let mut used_tag = format!("v{ver_clean}");
    let mut last_err = String::new();

    for (idx, url) in candidate_urls.iter().enumerate() {
        match download_and_extract_reshade_dlls(url, &dep_dir) {
            Ok(files) if !files.is_empty() => {
                if idx == 1 {
                    used_tag = "v6.8.0".to_string();
                }
                extracted.extend(files);
                break;
            }
            Ok(_) => {
                last_err = format!("No ReShade DLLs found inside {url}");
            }
            Err(e) => {
                last_err = e;
            }
        }
    }

    if !dep_dir.join("ReShade64.dll").exists() {
        return Err(format!(
            "Failed downloading ReShade Add-on runtime: {last_err}"
        ));
    }

    // Also fetch core ReShade shader framework headers so DLSS5_Feed.fx and LumeniteFX compile cleanly
    let shaders_dir = dep_dir.join("Shaders");
    let _ = fs::create_dir_all(&shaders_dir);
    for header in ["ReShade.fxh", "ReShadeUI.fxh", "DrawText.fxh"] {
        let header_url =
            format!("https://raw.githubusercontent.com/crosire/reshade-shaders/slim/Shaders/{header}");
        let dst = shaders_dir.join(header);
        if download_file_checked(&header_url, &dst, false).is_ok() {
            extracted.push(format!("Shaders/{header}"));
        }
    }

    Ok(DownloadAssetResult {
        success: true,
        tag: used_tag.clone(),
        cached_path: dep_dir.to_string_lossy().to_string(),
        file_count: extracted.len(),
        files: extracted,
        message: format!(
            "Fetched ReShade Add-on Host ({used_tag}, 64-bit + 32-bit + .fxh headers) into {}",
            dep_dir.display()
        ),
    })
}

fn download_and_extract_reshade_dlls(url: &str, dep_dir: &Path) -> Result<Vec<String>, String> {
    let temp_exe = dep_dir.join("_reshade_addon_setup.tmp");
    download_file_checked(url, &temp_exe, true)?;

    let file = File::open(&temp_exe)
        .map_err(|e| format!("Failed opening ReShade setup archive: {e}"))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| format!("ReShade setup from {url} was not a valid ZIP archive: {e}"))?;

    let mut out_files = Vec::new();
    for i in 0..archive.len() {
        let Ok(mut entry) = archive.by_index(i) else {
            continue;
        };
        if entry.is_dir() {
            continue;
        }
        let Some(enclosed) = entry.enclosed_name() else {
            continue;
        };
        let Some(fname) = enclosed.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if fname.eq_ignore_ascii_case("ReShade64.dll")
            || fname.eq_ignore_ascii_case("ReShade32.dll")
        {
            let dst = dep_dir.join(fname);
            let mut out =
                File::create(&dst).map_err(|e| format!("Failed creating {fname}: {e}"))?;
            io::copy(&mut entry, &mut out)
                .map_err(|e| format!("Failed extracting {fname}: {e}"))?;
            out_files.push(fname.to_string());
        }
    }

    let _ = fs::remove_file(&temp_exe);
    Ok(out_files)
}

fn sync_optiscaler_nr(paths: &AppPaths) -> Result<DownloadAssetResult, String> {
    let dep_dir = paths.deps_cache_dir.join("optiscaler");
    fs::create_dir_all(&dep_dir)
        .map_err(|e| format!("Failed creating optiscaler cache: {e}"))?;

    // Fetch the DLSS 5 Neural Rendering OptiScaler build (standard .zip with [DlssNr] support)
    let (tag, zip_url) = resolve_github_zip_release("jlrouzies-fr/OptiScaler-DLSSNR-PreSR-Multipass")
        .unwrap_or_else(|| {
            (
                "v0.8.93".to_string(),
                "https://github.com/jlrouzies-fr/OptiScaler-DLSSNR-PreSR-Multipass/releases/download/v0.8.93/OptiScaler-NR-v0.8.93.zip".to_string(),
            )
        });

    let files = download_and_extract_url(&zip_url, &dep_dir, None, None)?;
    Ok(DownloadAssetResult {
        success: true,
        tag: tag.clone(),
        cached_path: dep_dir.to_string_lossy().to_string(),
        file_count: files.len(),
        files,
        message: format!(
            "Fetched OptiScaler DLSS 5 Neural Rendering build ({tag}) into {}",
            dep_dir.display()
        ),
    })
}

fn sync_dlss5_feeder(paths: &AppPaths) -> Result<DownloadAssetResult, String> {
    let dep_dir = paths.deps_cache_dir.join("dlss5_feeder");
    fs::create_dir_all(&dep_dir)
        .map_err(|e| format!("Failed creating dlss5_feeder cache: {e}"))?;

    let (tag, zip_url) = resolve_github_zip_release("jlrouzies-fr/DLSS5-Feeder")
        .unwrap_or_else(|| {
            (
                "v2.0.0".to_string(),
                "https://github.com/jlrouzies-fr/DLSS5-Feeder/releases/download/v2.0.0/DLSS5-Feeder-2.0.0.zip".to_string(),
            )
        });

    let files = download_and_extract_url(&zip_url, &dep_dir, None, None)?;
    Ok(DownloadAssetResult {
        success: true,
        tag: tag.clone(),
        cached_path: dep_dir.to_string_lossy().to_string(),
        file_count: files.len(),
        files,
        message: format!(
            "Fetched DLSS5-Feeder ({tag}, 64-bit + 32-bit host64 + DLSS5_Feed.fx) into {}",
            dep_dir.display()
        ),
    })
}

fn sync_renodx_dlss5(paths: &AppPaths) -> Result<DownloadAssetResult, String> {
    let dep_dir = paths.deps_cache_dir.join("renodx");
    fs::create_dir_all(&dep_dir)
        .map_err(|e| format!("Failed creating renodx cache: {e}"))?;

    let (tag, zip_url) = resolve_rhi_repo_asset("renodx-dlss5")
        .unwrap_or_else(|| {
            (
                "renodx-dlss5-10.8.0".to_string(),
                "https://github.com/RankFTW/rhi-repo/releases/download/renodx-dlss5-10.8.0/renodx-dlss5_10.8.0.zip".to_string(),
            )
        });

    let files = download_and_extract_url(&zip_url, &dep_dir, None, None)?;
    Ok(DownloadAssetResult {
        success: true,
        tag: tag.clone(),
        cached_path: dep_dir.to_string_lossy().to_string(),
        file_count: files.len(),
        files,
        message: format!(
            "Fetched RenoDX DLSS 5 Add-on ({tag}) into {}",
            dep_dir.display()
        ),
    })
}

fn sync_lumenite_fx(paths: &AppPaths) -> Result<DownloadAssetResult, String> {
    let dep_dir = paths.deps_cache_dir.join("lumenite_fx");
    fs::create_dir_all(&dep_dir)
        .map_err(|e| format!("Failed creating lumenite_fx cache: {e}"))?;

    let zip_url = "https://codeload.github.com/umar-afzaal/LumeniteFX/zip/refs/heads/mainline";
    let files = download_and_extract_url(zip_url, &dep_dir, None, Some(true))?;
    Ok(DownloadAssetResult {
        success: true,
        tag: "mainline".to_string(),
        cached_path: dep_dir.to_string_lossy().to_string(),
        file_count: files.len(),
        files,
        message: format!(
            "Fetched LumeniteFX optical-flow shaders & textures into {}",
            dep_dir.display()
        ),
    })
}

fn sync_dgvoodoo2(paths: &AppPaths) -> Result<DownloadAssetResult, String> {
    let dep_dir = paths.deps_cache_dir.join("dgvoodoo2");
    fs::create_dir_all(&dep_dir)
        .map_err(|e| format!("Failed creating dgvoodoo2 cache: {e}"))?;

    let (tag, zip_url) = resolve_github_zip_release("dege-diosg/dgVoodoo2")
        .ok_or_else(|| "Could not resolve latest dgVoodoo2 release from GitHub.".to_string())?;

    let files = download_and_extract_url(&zip_url, &dep_dir, None, None)?;
    Ok(DownloadAssetResult {
        success: true,
        tag: tag.clone(),
        cached_path: dep_dir.to_string_lossy().to_string(),
        file_count: files.len(),
        files,
        message: format!("Fetched dgVoodoo2 D3D9 wrapper ({tag}) into {}", dep_dir.display()),
    })
}

fn sync_generic_github_release(
    paths: &AppPaths,
    dep_id: &str,
    github_repo: &str,
    install_into_tools: bool,
) -> Result<DownloadAssetResult, String> {
    let api_url = format!("https://api.github.com/repos/{github_repo}/releases/latest");
    let latest_resp = http_agent()
        .get(&api_url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .call();

    let release_json: serde_json::Value = match latest_resp {
        Ok(r) => r
            .into_json()
            .map_err(|e| format!("Failed parsing release JSON for {github_repo}: {e}"))?,
        Err(_) => {
            let list_url =
                format!("https://api.github.com/repos/{github_repo}/releases?per_page=5");
            let r = http_agent()
                .get(&list_url)
                .set("User-Agent", USER_AGENT)
                .set("Accept", "application/vnd.github+json")
                .call()
                .map_err(|e| format!("Failed querying GitHub releases for {github_repo}: {e}"))?;
            let list: Vec<serde_json::Value> = r
                .into_json()
                .map_err(|e| format!("Failed parsing release list for {github_repo}: {e}"))?;
            list.into_iter().next().ok_or_else(|| {
                format!("No published releases found on GitHub for {github_repo}.")
            })?
        }
    };

    let tag = release_json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("latest")
        .to_string();

    let (download_url, _asset_name, _size_label) =
        pick_best_windows_github_asset(&release_json).unwrap_or_else(|| {
            let zipball = release_json
                .get("zipball_url")
                .and_then(|v| v.as_str())
                .map(String::from)
                .unwrap_or_else(|| {
                    format!("https://github.com/{github_repo}/archive/refs/tags/{tag}.zip")
                });
            (zipball, format!("{dep_id}-{tag}.zip"), "Archive".to_string())
        });

    let target_dir = if install_into_tools {
        paths.tools_dir.join(sanitize_segment(dep_id))
    } else {
        paths.deps_cache_dir.join(sanitize_segment(dep_id))
    };
    fs::create_dir_all(&target_dir)
        .map_err(|e| format!("Failed creating cache directory: {e}"))?;

    let files = download_and_extract_url(&download_url, &target_dir, None, None)?;
    Ok(DownloadAssetResult {
        success: true,
        tag: tag.clone(),
        cached_path: target_dir.to_string_lossy().to_string(),
        file_count: files.len(),
        files,
        message: format!(
            "Fetched {github_repo} ({tag}) into {}",
            target_dir.to_string_lossy()
        ),
    })
}

fn resolve_latest_github_tag(repo: &str) -> Result<String, String> {
    let url = format!("https://api.github.com/repos/{repo}/releases?per_page=5");
    let resp = http_agent()
        .get(&url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| e.to_string())?;
    let list: Vec<serde_json::Value> = resp.into_json().map_err(|e| e.to_string())?;
    for rel in list {
        if let Some(tag) = rel.get("tag_name").and_then(|v| v.as_str()) {
            if !tag.trim().is_empty() {
                return Ok(tag.trim().to_string());
            }
        }
    }
    Err("No tags found".to_string())
}

fn resolve_latest_tag_from_tags_api(repo: &str) -> Option<String> {
    let url = format!("https://api.github.com/repos/{repo}/tags?per_page=1");
    let resp = http_agent()
        .get(&url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .call()
        .ok()?;
    let list: Vec<serde_json::Value> = resp.into_json().ok()?;
    list.first()?
        .get("name")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
}

fn resolve_github_zip_release(repo: &str) -> Option<(String, String)> {
    let url = format!("https://api.github.com/repos/{repo}/releases?per_page=10");
    let resp = http_agent()
        .get(&url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .call()
        .ok()?;
    let list: Vec<serde_json::Value> = resp.into_json().ok()?;
    for rel in list {
        let tag = rel.get("tag_name").and_then(|v| v.as_str())?.to_string();
        if let Some(assets) = rel.get("assets").and_then(|v| v.as_array()) {
            for asset in assets {
                let name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let dl = asset
                    .get("browser_download_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let lower = name.to_lowercase();
                if lower.ends_with(".zip")
                    && !lower.contains("linux")
                    && !lower.contains("dbg")
                    && !dl.is_empty()
                {
                    return Some((tag, dl.to_string()));
                }
            }
        }
    }
    None
}

fn resolve_rhi_repo_asset(tag_prefix: &str) -> Option<(String, String)> {
    let url = "https://api.github.com/repos/RankFTW/rhi-repo/releases?per_page=30";
    let resp = http_agent()
        .get(url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .call()
        .ok()?;
    let list: Vec<serde_json::Value> = resp.into_json().ok()?;
    let prefix_lower = tag_prefix.to_lowercase();

    for rel in list {
        let tag = rel
            .get("tag_name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if !tag.to_lowercase().starts_with(&prefix_lower) {
            continue;
        }
        if let Some(assets) = rel.get("assets").and_then(|v| v.as_array()) {
            for asset in assets {
                let name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let dl = asset
                    .get("browser_download_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if name.to_lowercase().ends_with(".zip") && !dl.is_empty() {
                    return Some((tag, dl.to_string()));
                }
            }
        }
    }
    None
}

fn pick_best_windows_github_asset(rel: &serde_json::Value) -> Option<(String, String, String)> {
    let assets = rel.get("assets")?.as_array()?;
    let mut best: Option<(i32, String, String, u64)> = None;

    for asset in assets {
        let name = asset.get("name")?.as_str()?;
        let url = asset.get("browser_download_url")?.as_str()?;
        let size = asset.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
        let lower = name.to_lowercase();

        // Never pick Linux or macOS assets on Windows!
        if lower.contains("linux") || lower.contains("macos") || lower.contains("darwin") {
            continue;
        }

        let mut score = if lower.ends_with(".zip") {
            100
        } else if lower.ends_with(".addon64") || lower.ends_with(".dll") {
            95
        } else if lower.ends_with(".exe") {
            85
        } else {
            5
        };

        if lower.contains("win") || lower.contains("x64") {
            score += 10;
        }

        if best.as_ref().map(|(s, _, _, _)| score > *s).unwrap_or(true) {
            best = Some((score, url.to_string(), name.to_string(), size));
        }
    }

    best.map(|(_, url, name, size)| {
        let mb = if size > 0 {
            format!("{:.1} MB", (size as f64) / (1024.0 * 1024.0))
        } else {
            "Release Asset".to_string()
        };
        (url, name, mb)
    })
}

fn download_file_checked(url: &str, dst: &Path, require_pe_header: bool) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed creating dir: {e}"))?;
    }
    let resp = http_agent()
        .get(url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| format!("HTTP request failed for {url}: {e}"))?;

    let tmp = dst.with_extension("download_tmp");
    let mut reader = resp.into_reader();
    {
        let mut out =
            File::create(&tmp).map_err(|e| format!("Failed creating temp file: {e}"))?;
        if let Err(e) = io::copy(&mut reader, &mut out) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Failed writing downloaded bytes: {e}"));
        }
    }

    if require_pe_header {
        let mut f = File::open(&tmp).map_err(|e| e.to_string())?;
        let mut magic = [0u8; 2];
        if f.read_exact(&mut magic).is_err() || magic != [0x4D, 0x5A] {
            let _ = fs::remove_file(&tmp);
            return Err(format!(
                "Downloaded file from {url} did not have a valid Windows MZ PE header."
            ));
        }
    }

    if dst.exists() {
        let _ = fs::remove_file(dst);
    }
    fs::rename(&tmp, dst).map_err(|e| format!("Failed saving {}: {e}", dst.display()))
}

fn download_and_extract_url(
    url: &str,
    target_dir: &Path,
    prefer_extract_prefix: Option<&str>,
    strip_single_top_folder: Option<bool>,
) -> Result<Vec<String>, String> {
    let resp = http_agent()
        .get(url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| format!("Download failed from {url}: {e}"))?;

    let file_name = url
        .split('?')
        .next()
        .unwrap_or(url)
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("release_asset.zip");
    let safe_file_name = sanitize_segment(file_name);

    let parent_dir = target_dir.parent().unwrap_or(target_dir);
    let target_name = target_dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("cache");
    let pid = std::process::id();
    let staging_dir = parent_dir.join(format!(
        ".staging_{}_{}",
        sanitize_segment(target_name),
        pid
    ));
    let _ = fs::remove_dir_all(&staging_dir);
    fs::create_dir_all(&staging_dir)
        .map_err(|e| format!("Failed creating staging directory: {e}"))?;

    let run_staged = || -> Result<Vec<String>, String> {
        let temp_path = staging_dir.join(format!("_download_{safe_file_name}"));
        let mut reader = resp.into_reader();
        {
            let mut out = File::create(&temp_path)
                .map_err(|e| format!("Failed creating download file: {e}"))?;
            io::copy(&mut reader, &mut out)
                .map_err(|e| format!("Failed saving downloaded bytes: {e}"))?;
        }

        let is_zip =
            safe_file_name.to_lowercase().ends_with(".zip") || is_zip_magic(&temp_path);
        let mut extracted_files = Vec::new();

        if is_zip {
            let file = File::open(&temp_path)
                .map_err(|e| format!("Failed opening downloaded zip: {e}"))?;
            let mut archive = zip::ZipArchive::new(file)
                .map_err(|e| format!("Invalid ZIP archive from {url}: {e}"))?;

            let strip_root = strip_single_top_folder.unwrap_or(false);

            for i in 0..archive.len() {
                let mut entry = archive
                    .by_index(i)
                    .map_err(|e| format!("Failed reading archive entry #{i}: {e}"))?;
                if entry.is_dir() {
                    continue;
                }
                let Some(enclosed) = entry.enclosed_name() else {
                    continue;
                };
                let entry_file_name = enclosed
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_string();
                let entry_lower = entry_file_name.to_lowercase();

                if let Some(filter) = prefer_extract_prefix {
                    let filter_lower = filter.to_lowercase();
                    let path_lower = enclosed.to_string_lossy().to_lowercase();
                    let matches_dll = if filter_lower.ends_with(".dll") {
                        entry_lower == filter_lower
                    } else {
                        entry_lower.starts_with(&filter_lower) && entry_lower.ends_with(".dll")
                    };
                    if !matches_dll
                        || path_lower.contains("/dev/")
                        || path_lower.contains("\\dev\\")
                        || path_lower.contains("linux")
                        || path_lower.contains("arm64")
                    {
                        continue;
                    }
                    let flat_out = staging_dir.join(&entry_lower);
                    let mut out_file = File::create(&flat_out)
                        .map_err(|e| format!("Failed extracting {entry_lower}: {e}"))?;
                    io::copy(&mut entry, &mut out_file)
                        .map_err(|e| format!("Failed writing {entry_lower}: {e}"))?;
                    extracted_files.push(entry_lower);
                    continue;
                }

                let rel_path: PathBuf = if strip_root {
                    let comps: Vec<_> = enclosed.components().collect();
                    if comps.len() > 1 {
                        comps[1..].iter().collect()
                    } else {
                        enclosed
                    }
                } else {
                    enclosed
                };

                let out_path = staging_dir.join(&rel_path);
                if let Some(parent) = out_path.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|e| format!("Failed creating extracted directory: {e}"))?;
                }
                let mut out_file = File::create(&out_path).map_err(|e| {
                    format!("Failed creating extracted file {}: {e}", rel_path.display())
                })?;
                io::copy(&mut entry, &mut out_file).map_err(|e| {
                    format!("Failed writing extracted file {}: {e}", rel_path.display())
                })?;
                extracted_files.push(rel_path.to_string_lossy().to_string());
            }

            let _ = fs::remove_file(&temp_path);
        } else {
            let final_path = staging_dir.join(&safe_file_name);
            fs::rename(&temp_path, &final_path)
                .map_err(|e| format!("Failed moving downloaded asset: {e}"))?;
            extracted_files.push(safe_file_name.clone());
        }

        Ok(extracted_files)
    };

    let extracted_files = match run_staged() {
        Ok(files) => files,
        Err(e) => {
            let _ = fs::remove_dir_all(&staging_dir);
            return Err(e);
        }
    };

    if extracted_files.is_empty() {
        let _ = fs::remove_dir_all(&staging_dir);
        return Ok(Vec::new());
    }

    let backup_old = parent_dir.join(format!(
        ".backup_{}_{}",
        sanitize_segment(target_name),
        pid
    ));
    let _ = fs::remove_dir_all(&backup_old);
    let had_existing = target_dir.exists();
    if had_existing {
        fs::rename(target_dir, &backup_old)
            .map_err(|e| format!("Failed preparing atomic cache swap: {e}"))?;
    }
    if let Err(e) = fs::rename(&staging_dir, target_dir) {
        if had_existing {
            let _ = fs::rename(&backup_old, target_dir);
        }
        let _ = fs::remove_dir_all(&staging_dir);
        return Err(format!("Failed committing extracted cache: {e}"));
    }
    if had_existing {
        let _ = fs::remove_dir_all(&backup_old);
    }

    Ok(extracted_files)
}

fn is_zip_magic(path: &Path) -> bool {
    let Ok(mut f) = File::open(path) else {
        return false;
    };
    let mut magic = [0u8; 4];
    f.read_exact(&mut magic).is_ok() && magic[0] == 0x50 && magic[1] == 0x4B
}

pub fn sanitize_segment(input: &str) -> String {
    let mapped: String = input
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = mapped.trim_matches('.').replace("..", "_");
    let final_str = trimmed.trim_matches('.');
    if final_str.is_empty() || final_str == "." || final_str == ".." {
        "item".to_string()
    } else {
        final_str.to_string()
    }
}

fn delete_child_entry_safely(root: &Path, id: &str, label: &str) -> Result<(), String> {
    let raw = id.trim();
    if raw.is_empty() || raw == "." || raw == ".." || raw.contains(['/', '\\']) {
        return Err(format!("Invalid {label} identifier."));
    }
    if !root.exists() {
        return Ok(());
    }
    let canon_root = root
        .canonicalize()
        .map_err(|e| format!("Failed resolving {label} root: {e}"))?;

    let safe_id = sanitize_segment(raw);
    let mut candidates = vec![root.join(&safe_id)];
    if safe_id != raw {
        candidates.push(root.join(raw));
    }

    for cand in candidates {
        if !cand.exists() {
            continue;
        }
        let canon_target = cand
            .canonicalize()
            .map_err(|e| format!("Failed resolving {label} path: {e}"))?;
        if canon_target == canon_root || !canon_target.starts_with(&canon_root) {
            return Err(format!(
                "Refused deleting {label}: target escapes managed cache directory."
            ));
        }
        if canon_target.is_dir() {
            fs::remove_dir_all(&canon_target)
                .map_err(|e| format!("Failed deleting cached {label}: {e}"))?;
        } else if canon_target.is_file() {
            fs::remove_file(&canon_target)
                .map_err(|e| format!("Failed deleting cached {label}: {e}"))?;
        }
    }
    Ok(())
}

pub fn delete_cached_dlss_version(paths: &AppPaths, version_slug: &str) -> Result<(), String> {
    delete_child_entry_safely(&paths.dlss_cache_dir, version_slug, "DLSS version")
}

pub fn delete_cached_dependency(paths: &AppPaths, dep_id: &str) -> Result<(), String> {
    delete_child_entry_safely(&paths.deps_cache_dir, dep_id, "dependency")?;
    if dep_id.trim().eq_ignore_ascii_case("nvidiaProfileInspector") {
        delete_child_entry_safely(&paths.tools_dir, dep_id, "tool dependency")?;
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedSemVer {
    core: Vec<u64>,
    is_prerelease: bool,
    prerelease: Vec<String>,
}

fn parse_semver(ver: &str) -> ParsedSemVer {
    let trimmed = ver.trim().trim_start_matches(['v', 'V']);
    let without_build = trimmed.split('+').next().unwrap_or(trimmed);
    let (core_str, pre_str) = match without_build.split_once('-') {
        Some((c, p)) if !p.trim().is_empty() => (c, Some(p.trim())),
        _ => (without_build, None),
    };
    let core: Vec<u64> = core_str
        .split('.')
        .filter_map(|part| part.trim().parse::<u64>().ok())
        .collect();
    let prerelease: Vec<String> = pre_str
        .map(|p| {
            p.split('.')
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    ParsedSemVer {
        core,
        is_prerelease: pre_str.is_some(),
        prerelease,
    }
}

fn cmp_semver(a_str: &str, b_str: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let a = parse_semver(a_str);
    let b = parse_semver(b_str);
    let max_core = a.core.len().max(b.core.len());
    for i in 0..max_core {
        let av = a.core.get(i).copied().unwrap_or(0);
        let bv = b.core.get(i).copied().unwrap_or(0);
        if av != bv {
            return av.cmp(&bv);
        }
    }
    match (a.is_prerelease, b.is_prerelease) {
        (false, true) => return Ordering::Greater,
        (true, false) => return Ordering::Less,
        (false, false) => return Ordering::Equal,
        (true, true) => {}
    }
    let max_pre = a.prerelease.len().max(b.prerelease.len());
    for i in 0..max_pre {
        match (a.prerelease.get(i), b.prerelease.get(i)) {
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (None, None) => return Ordering::Equal,
            (Some(ap), Some(bp)) => {
                let ord = match (ap.parse::<u64>(), bp.parse::<u64>()) {
                    (Ok(an), Ok(bn)) => an.cmp(&bn),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => ap.cmp(bp),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
        }
    }
    Ordering::Equal
}

fn is_newer_semver(candidate: &str, current: &str) -> bool {
    cmp_semver(candidate, current) == std::cmp::Ordering::Greater
}

fn is_allowed_app_update_url(url: &str) -> bool {
    let trimmed = url.trim();
    let Some(without_scheme) = trimmed.strip_prefix("https://") else {
        return false;
    };
    let (host_port, rest) = without_scheme
        .split_once('/')
        .unwrap_or((without_scheme, ""));
    let host = host_port.split(':').next().unwrap_or("").to_ascii_lowercase();
    let path_only = rest.split(['?', '#']).next().unwrap_or("");
    let path_lower = path_only.to_ascii_lowercase();
    let has_valid_ext = path_lower.ends_with(".exe") || path_lower.ends_with(".zip");
    match host.as_str() {
        "github.com" => {
            path_only.starts_with("ARS-Nova401/ngx-inspector/releases/download/") && has_valid_ext
        }
        "objects.githubusercontent.com" | "release-assets.githubusercontent.com" => {
            let rest_lower = rest.to_ascii_lowercase();
            let has_repo_hint = rest_lower.contains("ngx-inspector");
            has_repo_hint && (has_valid_ext || rest_lower.contains(".exe") || rest_lower.contains(".zip"))
        }
        _ => false,
    }
}

fn parse_sha256sums_for_asset(sums_text: &str, expected_file: &str) -> Option<String> {
    let cleaned_target = expected_file.trim().to_ascii_lowercase();
    for raw_line in sums_text.trim_start_matches('\u{feff}').lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(fname) = parts.next() else {
            continue;
        };
        let fname_clean = fname.trim_start_matches('*').trim();
        let base = Path::new(fname_clean)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(fname_clean)
            .to_ascii_lowercase();
        if base == cleaned_target && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn compute_sha256_hex(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("Failed opening file for SHA-256 check: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65_536];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Failed reading bytes for SHA-256 check: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

fn verify_app_update_against_release_sha256sums(
    download_url: &str,
    downloaded_file: &Path,
    asset_file_name: &str,
) -> Result<(), String> {
    let tag_opt = download_url
        .split("/ARS-Nova401/ngx-inspector/releases/download/")
        .nth(1)
        .and_then(|tail| tail.split('/').next())
        .filter(|s| !s.is_empty())
        .map(String::from);

    let sums_url = if let Some(tag) = tag_opt {
        format!(
            "https://github.com/ARS-Nova401/ngx-inspector/releases/download/{tag}/SHA256SUMS.txt"
        )
    } else {
        let rel_api = "https://api.github.com/repos/ARS-Nova401/ngx-inspector/releases/latest";
        let Ok(resp) = http_agent()
            .get(rel_api)
            .set("User-Agent", USER_AGENT)
            .set("Accept", "application/vnd.github+json")
            .call()
        else {
            return Ok(());
        };
        let Ok(rel_json) = resp.into_json::<serde_json::Value>() else {
            return Ok(());
        };
        let Some(url) = rel_json
            .get("assets")
            .and_then(|v| v.as_array())
            .and_then(|arr| {
                arr.iter().find_map(|a| {
                    let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
                    if name.eq_ignore_ascii_case("SHA256SUMS.txt") {
                        a.get("browser_download_url")
                            .and_then(|v| v.as_str())
                            .map(String::from)
                    } else {
                        None
                    }
                })
            })
        else {
            return Ok(());
        };
        url
    };

    let Ok(resp) = http_agent()
        .get(&sums_url)
        .set("User-Agent", USER_AGENT)
        .call()
    else {
        return Ok(());
    };
    let sums_text = resp
        .into_string()
        .map_err(|e| format!("Failed reading SHA256SUMS.txt: {e}"))?;
    let Some(expected_hash) = parse_sha256sums_for_asset(&sums_text, asset_file_name) else {
        return Ok(());
    };

    let actual_hash = compute_sha256_hex(downloaded_file)?;
    if actual_hash != expected_hash {
        let _ = fs::remove_file(downloaded_file);
        return Err(format!(
            "Refused update launch: SHA-256 mismatch for {asset_file_name} (expected {expected_hash}, got {actual_hash})."
        ));
    }
    Ok(())
}

/// Queries https://api.github.com/repos/ARS-Nova401/ngx-inspector/releases for the newest
/// main-branch release and selects the matching Portable or Setup Windows x64 executable.
pub fn check_ngx_inspector_release_update(
    paths: &AppPaths,
    current_version: &str,
) -> Result<AppReleaseUpdateInfo, String> {
    let url = "https://api.github.com/repos/ARS-Nova401/ngx-inspector/releases?per_page=8";
    let resp = http_agent()
        .get(url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("Failed checking ngx-inspector GitHub Releases: {e}"))?;

    let releases: Vec<serde_json::Value> = resp
        .into_json()
        .map_err(|e| format!("Failed parsing ngx-inspector release JSON: {e}"))?;

    let chosen = releases
        .into_iter()
        .filter(|rel| {
            let draft = rel.get("draft").and_then(|v| v.as_bool()).unwrap_or(false);
            let prerelease = rel
                .get("prerelease")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let target = rel
                .get("target_commitish")
                .and_then(|v| v.as_str())
                .unwrap_or("main");
            !draft && !prerelease && (target.eq_ignore_ascii_case("main") || target.len() >= 7)
        })
        .max_by(|a, b| {
            let ta = a.get("tag_name").and_then(|v| v.as_str()).unwrap_or("0.0.0");
            let tb = b.get("tag_name").and_then(|v| v.as_str()).unwrap_or("0.0.0");
            cmp_semver(ta, tb)
        });

    let Some(rel) = chosen else {
        return Ok(AppReleaseUpdateInfo {
            current_version: current_version.to_string(),
            latest_version: current_version.to_string(),
            update_available: false,
            release_name: format!("ngx-inspector v{current_version}"),
            published_at: "Up to date".to_string(),
            release_url: "https://github.com/ARS-Nova401/ngx-inspector/releases".to_string(),
            download_url: String::new(),
            asset_name: String::new(),
            asset_size_mb: String::new(),
            notes: "No newer release published on GitHub yet.".to_string(),
            is_portable: paths.is_portable,
        });
    };

    let raw_tag = rel
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or(current_version)
        .trim();
    let latest_version = raw_tag.trim_start_matches(['v', 'V']).to_string();
    let update_available = is_newer_semver(&latest_version, current_version);

    let release_name = rel
        .get("name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(raw_tag)
        .to_string();

    let published_at = rel
        .get("published_at")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .chars()
        .take(10)
        .collect::<String>();

    let release_url = rel
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("https://github.com/ARS-Nova401/ngx-inspector/releases/latest")
        .to_string();

    let notes = rel
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .lines()
        .map(|l| {
            l.trim()
                .trim_start_matches('#')
                .trim_start_matches(['-', '*'])
                .replace("**", "")
                .replace("__", "")
                .replace('`', "")
                .trim()
                .to_string()
        })
        .filter(|l| !l.is_empty())
        .take(3)
        .collect::<Vec<_>>()
        .join(" · ");

    let mut download_url = String::new();
    let mut asset_name = String::new();
    let mut asset_size_mb = String::new();

    if let Some(assets) = rel.get("assets").and_then(|v| v.as_array()) {
        let preferred_suffix = if paths.is_portable {
            "portable.exe"
        } else {
            "setup.exe"
        };
        let picked = assets
            .iter()
            .find(|a| {
                a.get("name")
                    .and_then(|v| v.as_str())
                    .map(|n| n.to_lowercase().ends_with(preferred_suffix))
                    .unwrap_or(false)
            })
            .or_else(|| {
                assets.iter().find(|a| {
                    a.get("name")
                        .and_then(|v| v.as_str())
                        .map(|n| n.to_lowercase().ends_with(".exe"))
                        .unwrap_or(false)
                })
            });

        if let Some(asset) = picked {
            asset_name = asset
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            download_url = asset
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if let Some(bytes) = asset.get("size").and_then(|v| v.as_u64()) {
                asset_size_mb = format!("{:.1}", (bytes as f64) / (1024.0 * 1024.0));
            }
        }
    }

    Ok(AppReleaseUpdateInfo {
        current_version: current_version.to_string(),
        latest_version,
        update_available,
        release_name,
        published_at: if published_at.is_empty() {
            "Latest".to_string()
        } else {
            published_at
        },
        release_url,
        download_url,
        asset_name,
        asset_size_mb,
        notes: if notes.is_empty() {
            "Official Windows x64 build from ARS-Nova401/ngx-inspector main branch.".to_string()
        } else {
            notes
        },
        is_portable: paths.is_portable,
    })
}

/// Downloads the verified Windows x64 update binary from ARS-Nova401/ngx-inspector Releases,
/// validates its URL origin/path, SHA-256 (when SHA256SUMS.txt exists), and MZ PE header,
/// then launches the NSIS Setup wizard (or new Portable build).
pub fn download_and_apply_app_update(
    paths: &AppPaths,
    download_url: &str,
    asset_name: &str,
) -> Result<AppUpdateActionResult, String> {
    let trimmed_url = download_url.trim();
    if !is_allowed_app_update_url(trimmed_url) {
        return Err(
            "Refused update download: URL must originate from official ARS-Nova401/ngx-inspector GitHub Releases (.exe or .zip)."
                .to_string(),
        );
    }

    let url_tail = trimmed_url
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .rsplit('/')
        .next()
        .unwrap_or("");
    let raw_name = if asset_name.trim().is_empty() {
        url_tail
    } else {
        asset_name.trim()
    };
    let mut clean_name = sanitize_segment(raw_name);
    let url_lower = trimmed_url.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase();
    let is_zip_asset = url_lower.ends_with(".zip") || clean_name.to_ascii_lowercase().ends_with(".zip");

    if is_zip_asset {
        if !clean_name.to_ascii_lowercase().ends_with(".zip") {
            clean_name = "ngx-inspector-update.zip".to_string();
        }
    } else if clean_name.is_empty() || !clean_name.to_ascii_lowercase().ends_with(".exe") {
        clean_name = if paths.is_portable {
            "ngx-inspector-win64-portable-update.exe".to_string()
        } else {
            "ngx-inspector-win64-setup-update.exe".to_string()
        };
    }

    let dst_dir = if paths.is_portable {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| paths.cache_dir.join("updates"))
    } else {
        std::env::temp_dir().join("ngx-inspector-updates")
    };

    fs::create_dir_all(&dst_dir)
        .map_err(|e| format!("Failed creating update staging directory: {e}"))?;

    let mut dst_path = dst_dir.join(&clean_name);
    if let Ok(cur_exe) = std::env::current_exe() {
        if cur_exe == dst_path {
            dst_path = dst_dir.join(format!("updated_{clean_name}"));
        }
    }

    download_file_checked(trimmed_url, &dst_path, !is_zip_asset)?;

    let hash_target_name = if !url_tail.is_empty() { url_tail } else { &clean_name };
    verify_app_update_against_release_sha256sums(trimmed_url, &dst_path, hash_target_name)?;

    let launch_path = if is_zip_asset {
        let zip_file = File::open(&dst_path)
            .map_err(|e| format!("Failed opening update zip archive: {e}"))?;
        let mut archive = zip::ZipArchive::new(zip_file)
            .map_err(|e| format!("Update asset is not a valid ZIP archive: {e}"))?;
        let mut extracted_exe = None;
        for i in 0..archive.len() {
            let Ok(mut entry) = archive.by_index(i) else {
                continue;
            };
            if entry.is_dir() {
                continue;
            }
            let Some(enclosed) = entry.enclosed_name() else {
                continue;
            };
            let fname = enclosed.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if fname.to_ascii_lowercase().ends_with(".exe") {
                let exe_name = sanitize_segment(fname);
                let out_exe = dst_dir.join(&exe_name);
                let mut out_f = File::create(&out_exe)
                    .map_err(|e| format!("Failed creating extracted update exe: {e}"))?;
                io::copy(&mut entry, &mut out_f)
                    .map_err(|e| format!("Failed writing extracted update exe: {e}"))?;
                extracted_exe = Some(out_exe);
                break;
            }
        }
        extracted_exe.ok_or_else(|| "Update archive did not contain a Windows .exe installer.".to_string())?
    } else {
        dst_path.clone()
    };

    let mut launched_installer = false;
    if let Ok(_child) = Command::new(&launch_path).spawn() {
        launched_installer = true;
    }

    let msg = if paths.is_portable {
        if launched_installer {
            format!(
                "Downloaded and launched {} in {}. You can now close this older portable window.",
                launch_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&clean_name),
                dst_dir.display()
            )
        } else {
            format!("Downloaded portable update to {}.", launch_path.display())
        }
    } else if launched_installer {
        format!(
            "Downloaded and started installer {}. Follow the setup prompt to complete the update.",
            clean_name
        )
    } else {
        format!("Downloaded installer to {}.", launch_path.display())
    };

    Ok(AppUpdateActionResult {
        success: true,
        downloaded_path: launch_path.to_string_lossy().to_string(),
        launched_installer,
        message: msg,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_orders_prereleases_below_release() {
        assert!(is_newer_semver("0.9.0", "0.9.0-rc1"));
        assert!(!is_newer_semver("0.9.0-rc1", "0.9.0"));
        assert!(is_newer_semver("0.9.0-rc.2", "0.9.0-rc.1"));
        assert!(is_newer_semver("v0.8.1", "0.8.0"));
        assert!(!is_newer_semver("0.8.0+build5", "0.8.0"));
    }

    #[test]
    fn sanitize_segment_blocks_traversal_and_dots() {
        assert_eq!(sanitize_segment(".."), "item");
        assert_eq!(sanitize_segment("."), "item");
        assert_eq!(sanitize_segment("../evil\\dll"), ".._evil_dll".trim_matches('.'));
        assert!(!sanitize_segment("../../etc/passwd").contains('/'));
        assert!(!sanitize_segment("../../etc/passwd").contains('\\'));
        assert_ne!(sanitize_segment("..."), "..");
    }

    #[test]
    fn allowed_app_update_url_validates_origin_repo_and_ext() {
        assert!(is_allowed_app_update_url(
            "https://github.com/ARS-Nova401/ngx-inspector/releases/download/v0.8.0/ngx-inspector-v0.8.0-win64-setup.exe"
        ));
        assert!(is_allowed_app_update_url(
            "https://release-assets.githubusercontent.com/github-production-release-asset/123/ngx-inspector-v0.8.0-win64-portable.exe?sig=abc"
        ));
        assert!(!is_allowed_app_update_url(
            "https://github.com/attacker/ngx-inspector/releases/download/v1.0.0/evil.exe"
        ));
        assert!(!is_allowed_app_update_url(
            "http://github.com/ARS-Nova401/ngx-inspector/releases/download/v0.8.0/setup.exe"
        ));
        assert!(!is_allowed_app_update_url(
            "https://github.com/ARS-Nova401/ngx-inspector/releases/download/v0.8.0/notes.txt"
        ));
    }

    #[test]
    fn parses_sha256sums_with_optional_utf8_bom() {
        let content = "\u{feff}0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  ngx-inspector-v0.8.0-win64-setup.exe\n";
        let matched = parse_sha256sums_for_asset(content, "ngx-inspector-v0.8.0-win64-setup.exe");
        assert_eq!(
            matched.as_deref(),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        );
    }
}
