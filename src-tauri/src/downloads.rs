use crate::models::{DownloadAssetResult, GithubDlssReleaseItem};
use crate::storage::AppPaths;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

const USER_AGENT: &str = "ngx-inspector/0.6.0 (https://github.com/ARS-Nova401/ngx-inspector)";

pub fn fetch_nvidia_dlss_releases() -> Result<Vec<GithubDlssReleaseItem>, String> {
    let url = "https://api.github.com/repos/NVIDIA/DLSS/releases?per_page=10";
    let resp = ureq::get(url)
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

        // Always point directly to the official Windows x64 nvngx_dlss.dll inside NVIDIA/DLSS tag
        // (avoids accidentally picking Linux demo .zip assets).
        let direct_win_dll = format!(
            "https://raw.githubusercontent.com/NVIDIA/DLSS/{tag}/lib/Windows_x86_64/rel/nvngx_dlss.dll"
        );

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
            size_mb: "58.9 MB".to_string(),
            notes: format!("Official Windows x64 NGX DLL ({name_str}) from NVIDIA/DLSS."),
        });
    }

    Ok(out)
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

    let expected_dll = if id_lower.contains("dlss_fg") || url_lower.contains("dlssg") {
        "nvngx_dlssg.dll"
    } else if id_lower.contains("dlss_rr") || url_lower.contains("dlssd") {
        "nvngx_dlssd.dll"
    } else {
        "nvngx_dlss.dll"
    };

    // If caller passed a direct .dll URL (and not Linux), try downloading it directly first
    if url_lower.ends_with(".dll") && !url_lower.contains("linux") {
        let out_path = target_dir.join(expected_dll);
        if download_file_checked(download_url, &out_path, true).is_ok() {
            return Ok(DownloadAssetResult {
                success: true,
                tag: format!("v{version}"),
                cached_path: target_dir.to_string_lossy().to_string(),
                file_count: 1,
                files: vec![expected_dll.to_string()],
                message: format!(
                    "Downloaded official Windows x64 {expected_dll} (v{version}) into {}",
                    target_dir.display()
                ),
            });
        }
    }

    // Resolve tag candidates on NVIDIA/DLSS (try exact requested version tag, then latest published tag, then v310.9.16)
    let short_ver = version.strip_suffix(".0").unwrap_or(version);
    let mut candidate_tags = vec![format!("v{short_ver}"), format!("v{version}")];
    if let Ok(latest_tag) = resolve_latest_github_tag("NVIDIA/DLSS") {
        if !candidate_tags.contains(&latest_tag) {
            candidate_tags.push(latest_tag);
        }
    }
    if !candidate_tags.iter().any(|t| t == "v310.9.16") {
        candidate_tags.push("v310.9.16".to_string());
    }

    let out_dll = target_dir.join(expected_dll);
    for tag in &candidate_tags {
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

    // Final fallback: extract Windows DLL from Windows demo/tag zip archive (never Linux)
    let fallback_zip = if (url_lower.ends_with(".zip") || url_lower.contains("/archive/"))
        && !url_lower.contains("linux")
    {
        download_url.to_string()
    } else {
        "https://github.com/NVIDIA/DLSS/releases/download/v310.9.16/ngx_dlss_demo_windows.zip"
            .to_string()
    };

    let files = download_and_extract_url(&fallback_zip, &target_dir, Some("nvngx_dlss"), None)?;
    if files.is_empty() {
        return Err(format!("Failed locating {expected_dll} in upstream NVIDIA/DLSS archive."));
    }

    Ok(DownloadAssetResult {
        success: true,
        tag: format!("v{version}"),
        cached_path: target_dir.to_string_lossy().to_string(),
        file_count: files.len(),
        files,
        message: format!(
            "Downloaded DLSS v{version} into {}",
            target_dir.to_string_lossy()
        ),
    })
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
    let latest_resp = ureq::get(&api_url)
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
            let r = ureq::get(&list_url)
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
    let resp = ureq::get(&url)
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
    let resp = ureq::get(&url)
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
    let resp = ureq::get(&url)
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
    let resp = ureq::get(url)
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
    let resp = ureq::get(url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| format!("HTTP request failed for {url}: {e}"))?;

    let tmp = dst.with_extension("download_tmp");
    let mut reader = resp.into_reader();
    {
        let mut out =
            File::create(&tmp).map_err(|e| format!("Failed creating temp file: {e}"))?;
        io::copy(&mut reader, &mut out)
            .map_err(|e| format!("Failed writing downloaded bytes: {e}"))?;
    }

    if require_pe_header {
        let mut f = File::open(&tmp).map_err(|e| e.to_string())?;
        let mut magic = [0u8; 2];
        if f.read_exact(&mut magic).is_err() || magic != [0x4D, 0x5A] {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Downloaded file from {url} did not have a valid Windows MZ PE header."));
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
    let resp = ureq::get(url)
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

    let temp_path = target_dir.join(format!("_download_{}", sanitize_segment(file_name)));
    let mut reader = resp.into_reader();
    {
        let mut out = File::create(&temp_path)
            .map_err(|e| format!("Failed creating download file: {e}"))?;
        io::copy(&mut reader, &mut out)
            .map_err(|e| format!("Failed saving downloaded bytes: {e}"))?;
    }

    let is_zip = file_name.to_lowercase().ends_with(".zip") || is_zip_magic(&temp_path);
    let mut extracted_files = Vec::new();

    if is_zip {
        let file = File::open(&temp_path)
            .map_err(|e| format!("Failed opening downloaded zip: {e}"))?;
        let mut archive = zip::ZipArchive::new(file)
            .map_err(|e| format!("Invalid ZIP archive from {url}: {e}"))?;

        let strip_root = strip_single_top_folder.unwrap_or(false);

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
            let entry_file_name = enclosed
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            let entry_lower = entry_file_name.to_lowercase();

            if let Some(prefix) = prefer_extract_prefix {
                let path_lower = enclosed.to_string_lossy().to_lowercase();
                if !entry_lower.starts_with(prefix)
                    || !entry_lower.ends_with(".dll")
                    || path_lower.contains("/dev/")
                    || path_lower.contains("\\dev\\")
                    || path_lower.contains("linux")
                {
                    continue;
                }
                let flat_out = target_dir.join(&entry_lower);
                let mut out_file = File::create(&flat_out)
                    .map_err(|e| format!("Failed extracting {}: {e}", entry_lower))?;
                io::copy(&mut entry, &mut out_file)
                    .map_err(|e| format!("Failed writing {}: {e}", entry_lower))?;
                extracted_files.push(entry_lower);
                continue;
            }

            let rel_path: PathBuf = if strip_root {
                let comps: Vec<_> = enclosed.components().collect();
                if comps.len() > 1 {
                    comps[1..].iter().collect()
                } else {
                    enclosed.to_path_buf()
                }
            } else {
                enclosed.to_path_buf()
            };

            let out_path = target_dir.join(&rel_path);
            if let Some(parent) = out_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Ok(mut out_file) = File::create(&out_path) {
                if io::copy(&mut entry, &mut out_file).is_ok() {
                    extracted_files.push(rel_path.to_string_lossy().to_string());
                }
            }
        }

        let _ = fs::remove_file(&temp_path);
    } else {
        let final_path = target_dir.join(file_name);
        if final_path.exists() {
            let _ = fs::remove_file(&final_path);
        }
        fs::rename(&temp_path, &final_path)
            .map_err(|e| format!("Failed moving downloaded asset: {e}"))?;
        extracted_files.push(file_name.to_string());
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
    input
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}
