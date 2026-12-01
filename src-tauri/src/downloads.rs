use crate::models::{DownloadAssetResult, GithubDlssReleaseItem};
use crate::storage::AppPaths;
use std::fs::{self, File};
use std::io;
use std::path::Path;

const USER_AGENT: &str = "ngx-inspector/0.4.0 (https://github.com/ARS-Nova401/ngx-inspector)";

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

        // Prefer a release asset (.zip/.dll), else fallback to GitHub tag zipball
        let (download_url, asset_name, size_mb) = pick_best_github_asset(&rel)
            .unwrap_or_else(|| {
                let zipball = rel
                    .get("zipball_url")
                    .and_then(|v| v.as_str())
                    .map(String::from)
                    .unwrap_or_else(|| {
                        format!("https://github.com/NVIDIA/DLSS/archive/refs/tags/{tag}.zip")
                    });
                (zipball, format!("NVIDIA-DLSS-{tag}.zip"), "SDK Archive".to_string())
            });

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
            download_url,
            asset_name,
            size_mb,
            notes: format!("Official GitHub Release ({name_str}) from NVIDIA/DLSS."),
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
    let target_dir = paths.dlss_cache_dir.join(sanitize_segment(version_id));
    fs::create_dir_all(&target_dir)
        .map_err(|e| format!("Failed creating DLSS cache folder: {e}"))?;

    // Resolve actual download URL (if caller passed a tag/releases page URL, fetch latest archive from NVIDIA/DLSS)
    let resolved_url = if download_url.ends_with(".zip")
        || download_url.ends_with(".dll")
        || download_url.contains("/releases/download/")
        || download_url.contains("/archive/")
        || download_url.contains("zipball")
    {
        download_url.to_string()
    } else {
        let short_tag = version.strip_suffix(".0").unwrap_or(version);
        format!("https://github.com/NVIDIA/DLSS/archive/refs/tags/v{short_tag}.zip")
    };

    let files = download_and_extract_url(&resolved_url, &target_dir, Some("nvngx_dlss"))?;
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

pub fn sync_and_download_github_repo(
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
            // Fallback to /releases?per_page=1 (covers repos that only publish pre-releases)
            let list_url = format!("https://api.github.com/repos/{github_repo}/releases?per_page=1");
            let r = ureq::get(&list_url)
                .set("User-Agent", USER_AGENT)
                .set("Accept", "application/vnd.github+json")
                .call()
                .map_err(|e| format!("Failed querying GitHub releases for {github_repo}: {e}"))?;
            let list: Vec<serde_json::Value> = r
                .into_json()
                .map_err(|e| format!("Failed parsing release list for {github_repo}: {e}"))?;
            list.into_iter()
                .next()
                .ok_or_else(|| format!("No published releases found on GitHub for {github_repo}."))?
        }
    };

    let tag = release_json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("latest")
        .to_string();

    let (download_url, _asset_name, _size_label) = pick_best_github_asset(&release_json)
        .unwrap_or_else(|| {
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

    let files = download_and_extract_url(&download_url, &target_dir, None)?;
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

fn pick_best_github_asset(rel: &serde_json::Value) -> Option<(String, String, String)> {
    let assets = rel.get("assets")?.as_array()?;
    let mut best: Option<(i32, String, String, u64)> = None;

    for asset in assets {
        let name = asset.get("name")?.as_str()?;
        let url = asset.get("browser_download_url")?.as_str()?;
        let size = asset.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
        let lower = name.to_lowercase();

        let score = if lower.ends_with(".zip") {
            100
        } else if lower.ends_with(".addon64") || lower.ends_with(".dll") {
            95
        } else if lower.ends_with(".exe") {
            85
        } else if lower.ends_with(".7z") {
            40
        } else {
            10
        };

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

fn download_and_extract_url(
    url: &str,
    target_dir: &Path,
    prefer_extract_prefix: Option<&str>,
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
                .to_lowercase();

            // For huge SDK archives like NVIDIA/DLSS, prioritize extracting the actual release DLLs
            // (nvngx_dlss*.dll) so disk stays ultra-light and clean!
            if let Some(prefix) = prefer_extract_prefix {
                let path_lower = enclosed.to_string_lossy().to_lowercase();
                if !entry_file_name.starts_with(prefix)
                    || !entry_file_name.ends_with(".dll")
                    || path_lower.contains("/dev/")
                    || path_lower.contains("\\dev\\")
                {
                    continue;
                }
                let flat_out = target_dir.join(&entry_file_name);
                let mut out_file = File::create(&flat_out)
                    .map_err(|e| format!("Failed extracting {}: {e}", entry_file_name))?;
                io::copy(&mut entry, &mut out_file)
                    .map_err(|e| format!("Failed writing {}: {e}", entry_file_name))?;
                extracted_files.push(entry_file_name);
                continue;
            }

            let out_path = target_dir.join(&enclosed);
            if let Some(parent) = out_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Ok(mut out_file) = File::create(&out_path) {
                if io::copy(&mut entry, &mut out_file).is_ok() {
                    extracted_files.push(enclosed.to_string_lossy().to_string());
                }
            }
        }

        // If selective prefix filter found 0 files, keep the archive as a fallback artifact
        if extracted_files.is_empty() {
            let fallback = target_dir.join(file_name);
            let _ = fs::rename(&temp_path, &fallback);
            extracted_files.push(file_name.to_string());
        } else {
            let _ = fs::remove_file(&temp_path);
        }
    } else {
        let final_path = target_dir.join(file_name);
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
    use std::io::Read;
    f.read_exact(&mut magic).is_ok() && magic[0] == 0x50 && magic[1] == 0x4B
}

fn sanitize_segment(input: &str) -> String {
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
