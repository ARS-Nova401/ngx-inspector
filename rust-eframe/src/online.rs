use crate::{platform, scan::Risk};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};

static DOWNLOAD_ID: AtomicU64 = AtomicU64::new(0);
use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const GITHUB: &str = "https://api.github.com/repos/NVIDIA/DLSS";
const WEEK: u64 = 7 * 24 * 60 * 60;

#[derive(Clone, Default, Deserialize, Serialize)]
pub struct Releases {
    pub checked_at: u64,
    pub entries: Vec<Release>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Release {
    #[serde(rename = "tag_name")]
    pub tag: String,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub binaries: Option<Vec<ReleaseBinary>>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct ReleaseBinary {
    pub name: String,
    pub size: u64,
}

impl Release {
    pub fn contains(&self, component: Component) -> bool {
        self.binaries
            .as_ref()
            .is_some_and(|items| items.iter().any(|file| file.name == component.filename()))
    }
}

impl Releases {
    pub fn due(&self) -> bool {
        now().saturating_sub(self.checked_at) >= WEEK
            || self
                .entries
                .iter()
                .all(|release| release.binaries.is_none())
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn curl(url: &str, max: u64) -> Result<std::process::Command, String> {
    if !url.starts_with("https://") || url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("Enter a valid HTTPS URL.".into());
    }
    let mut command = platform::system_tool("curl.exe");
    command
        .args([
            "--disable",
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--max-redirs",
            "4",
            "--connect-timeout",
            "6",
            "--max-time",
            "240",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-filesize",
        ])
        .arg(max.to_string())
        .args(["--user-agent", "ngx-inspector", "--url", url]);
    Ok(command)
}

pub fn get(url: &str, max: usize) -> Result<Vec<u8>, String> {
    let output = curl(url, max as u64)?
        .args(["--max-time", if max > 8_000_000 { "180" } else { "25" }])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    if output.stdout.len() > max {
        return Err("Download exceeds its allowed size.".into());
    }
    Ok(output.stdout)
}

pub fn release_cache(root: &Path) -> PathBuf {
    root.join("cache/dlss-releases.json")
}

pub fn refresh(root: &Path) -> Result<Releases, String> {
    let raw = get(&format!("{GITHUB}/releases?per_page=30"), 4_000_000)?;
    let entries: Vec<Release> = serde_json::from_slice(&raw).map_err(|error| error.to_string())?;
    let mut entries: Vec<_> = entries
        .into_iter()
        .filter(|item| !item.draft && !item.prerelease && valid_tag(&item.tag))
        .take(8)
        .collect();
    if entries.is_empty() {
        return Err("The upstream response contains no stable SDK releases.".into());
    }
    let workers: Vec<_> = entries
        .iter()
        .map(|release| {
            let tag = release.tag.clone();
            std::thread::spawn(move || {
                let raw = get(
                    &format!("{GITHUB}/contents/lib/Windows_x86_64/rel?ref={tag}"),
                    500_000,
                )
                .ok()?;
                let mut binaries: Vec<ReleaseBinary> = serde_json::from_slice(&raw).ok()?;
                binaries.retain(|file| {
                    file.size > 0 && Component::ALL.iter().any(|c| c.filename() == file.name)
                });
                Some(binaries)
            })
        })
        .collect();
    for (release, task) in entries.iter_mut().zip(workers) {
        release.binaries = task.join().ok().flatten();
    }
    if entries.iter().all(|release| release.binaries.is_none()) {
        return Err(
            "GitHub returned SDK tags, but the Windows binary inventory could not be verified."
                .into(),
        );
    }
    let releases = Releases {
        checked_at: now(),
        entries,
    };
    for release in &releases.entries {
        for component in Component::ALL {
            if let Some(path) = cached(root, &release.tag, component) {
                record_file_version(&path);
            }
        }
    }
    let bytes = serde_json::to_vec_pretty(&releases).map_err(|error| error.to_string())?;
    platform::atomic_write(&release_cache(root), &bytes).map_err(|error| error.to_string())?;
    Ok(releases)
}

fn valid_tag(tag: &str) -> bool {
    tag.strip_prefix('v').is_some_and(|version| {
        !version.is_empty()
            && version
                .split('.')
                .all(|segment| !segment.is_empty() && segment.bytes().all(|c| c.is_ascii_digit()))
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Component {
    Sr,
    Rr,
    Fg,
}

impl Component {
    pub const ALL: [Self; 3] = [Self::Sr, Self::Rr, Self::Fg];
    pub fn label(self) -> &'static str {
        match self {
            Self::Sr => "Super Resolution",
            Self::Rr => "Ray Reconstruction",
            Self::Fg => "Frame Generation",
        }
    }
    pub fn filename(self) -> &'static str {
        match self {
            Self::Sr => "nvngx_dlss.dll",
            Self::Rr => "nvngx_dlssd.dll",
            Self::Fg => "nvngx_dlssg.dll",
        }
    }
}

pub fn cached(root: &Path, tag: &str, component: Component) -> Option<PathBuf> {
    if !valid_tag(tag) {
        return None;
    }
    let file = root.join("cache/dlss").join(tag).join(component.filename());
    file.is_file().then_some(file)
}

pub fn download(root: &Path, tag: &str, component: Component) -> Result<PathBuf, String> {
    if !valid_tag(tag) {
        return Err("Invalid NVIDIA release tag.".into());
    }
    let relative = format!("lib/Windows_x86_64/rel/{}", component.filename());
    let url = format!("https://raw.githubusercontent.com/NVIDIA/DLSS/{tag}/{relative}");
    let bytes = get(&url, 110_000_000)?;
    if bytes.get(..2) != Some(b"MZ") {
        return Err("NVIDIA did not return a Windows DLL for this SDK release.".into());
    }
    let file = root.join("cache/dlss").join(tag).join(component.filename());
    let folder = root
        .join("cache/dlss")
        .join(tag)
        .join(format!(".verify-{}", std::process::id()));
    let quarantine = folder.join(component.filename());
    platform::atomic_write(&quarantine, &bytes).map_err(|error| error.to_string())?;
    let check = verify_nvidia(&quarantine);
    let _ = std::fs::remove_file(quarantine);
    let _ = std::fs::remove_dir(folder);
    check?;
    platform::atomic_write(&file, &bytes).map_err(|error| error.to_string())?;
    record_file_version(&file);
    Ok(file)
}

fn record_file_version(path: &Path) {
    if let Some(version) = platform::file_version(path) {
        let _ = platform::atomic_write(&path.with_extension("version.txt"), version.as_bytes());
    }
}

pub fn verify_nvidia(file: &Path) -> Result<(), String> {
    let script = r#"
        $ErrorActionPreference='Stop'
        $check = Get-AuthenticodeSignature -LiteralPath $env:NGX_PATH_0
        if ($check.Status -ne 'Valid' -or $check.SignerCertificate.Subject -notmatch '(?:^|,\s*)(?:CN|O)=NVIDIA Corporation(?:,|$)') {
            throw ('NVIDIA DLL signature validation failed: ' + $check.Status + ' (' + $check.SignerCertificate.Subject + ')')
        }
    "#;
    platform::powershell(script, &[file])?;
    Ok(())
}

pub fn steam_risk(id: u32) -> Result<(Risk, String), String> {
    let url =
        format!("https://store.steampowered.com/api/appdetails?appids={id}&filters=categories");
    let bytes = get(&url, 1_000_000)?;
    let parsed: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    let item = &parsed[id.to_string()];
    let categories = item["data"]["categories"]
        .as_array()
        .ok_or("Steam categories are unavailable.")?;
    let flagged = categories.iter().any(|category| {
        let id = category["id"].as_u64();
        let name = category["description"]
            .as_str()
            .unwrap_or("")
            .to_ascii_lowercase();
        matches!(
            id,
            Some(1 | 8 | 9 | 20 | 24 | 27 | 36 | 37 | 38 | 47 | 48 | 49)
        ) || ["multi-player", "multiplayer", "co-op", "pvp", "anti-cheat"]
            .iter()
            .any(|term| name.contains(term))
    });
    if flagged {
        return Ok((
            Risk::Online,
            "Steam multiplayer or anti-cheat category".into(),
        ));
    }
    if categories
        .iter()
        .any(|category| category["id"].as_u64() == Some(2))
    {
        return Ok((Risk::SinglePlayer, "Steam single-player category".into()));
    }
    Ok((
        Risk::Unknown,
        "Steam supplied no gameplay classification".into(),
    ))
}

pub fn artwork(id: u32) -> Result<Vec<u8>, String> {
    [
        format!(
            "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{id}/header.jpg"
        ),
        format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/header.jpg"),
    ]
    .into_iter()
    .find_map(|url| get(&url, 8_000_000).ok())
    .ok_or_else(|| "No Steam artwork available.".into())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Dependency {
    Feeder,
    OptiScaler,
    RenoDx,
    NeuralModel,
    Dxvk,
    DgVoodoo,
}

impl Dependency {
    pub const ALL: [Self; 6] = [
        Self::Feeder,
        Self::OptiScaler,
        Self::RenoDx,
        Self::NeuralModel,
        Self::Dxvk,
        Self::DgVoodoo,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Feeder => "DLSS5-Feeder",
            Self::OptiScaler => "OptiScaler DLSS-NR",
            Self::RenoDx => "RenoDX neural add-on",
            Self::NeuralModel => "Neural model archive",
            Self::Dxvk => "DXVK",
            Self::DgVoodoo => "dgVoodoo2",
        }
    }

    fn repo(self) -> &'static str {
        match self {
            Self::Feeder => "jlrouzies-fr/DLSS5-Feeder",
            Self::OptiScaler => "jlrouzies-fr/OptiScaler-DLSSNR-PreSR-Multipass",
            Self::RenoDx | Self::NeuralModel => "RankFTW/rhi-repo",
            Self::Dxvk => "doitsujin/dxvk",
            Self::DgVoodoo => "dege-diosg/dgVoodoo2",
        }
    }

    fn cache_key(self) -> &'static str {
        match self {
            Self::Feeder => "feeder",
            Self::OptiScaler => "optiscaler",
            Self::RenoDx => "renodx",
            Self::NeuralModel => "neural-model",
            Self::Dxvk => "dxvk",
            Self::DgVoodoo => "dgvoodoo",
        }
    }

    fn accepts(self, name: &str) -> bool {
        match self {
            Self::Feeder => name.starts_with("DLSS5-Feeder-") && name.ends_with(".zip"),
            Self::OptiScaler => name.starts_with("OptiScaler-NR-") && name.ends_with(".zip"),
            Self::RenoDx => name.starts_with("renodx-dlss5_") && name.ends_with(".zip"),
            Self::NeuralModel => name.starts_with("nvngx_dlssnr_") && name.ends_with("-nvidia.zip"),
            Self::Dxvk => {
                name.starts_with("dxvk-") && name.ends_with(".tar.gz") && !name.contains("native")
            }
            Self::DgVoodoo => name
                .strip_prefix("dgVoodoo")
                .and_then(|name| name.strip_suffix(".zip"))
                .is_some_and(|name| name.bytes().all(|c| c.is_ascii_digit() || c == b'_')),
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Asset {
    pub name: String,
    pub size: u64,
    browser_download_url: String,
    digest: Option<String>,
}

fn asset_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.ends_with('.')
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
}

pub fn dependency_cached(data: &Path, package: Dependency) -> Result<Asset, String> {
    let path = data
        .join("cache/dependencies")
        .join(format!("{}.json", package.cache_key()));
    match dependency(package) {
        Ok(asset) => {
            if let Ok(bytes) = serde_json::to_vec(&asset) {
                let _ = platform::atomic_write(&path, &bytes);
            }
            Ok(asset)
        }
        Err(error) => {
            let asset: Asset = serde_json::from_slice(
                &platform::read_bounded(&path, 30_000).map_err(|_| error.clone())?,
            )
            .map_err(|_| error.clone())?;
            if asset.approved_for(package) && asset.matches_file(&asset.cache_path(data)) {
                Ok(asset)
            } else {
                Err(error)
            }
        }
    }
}

pub fn dependency(package: Dependency) -> Result<Asset, String> {
    #[derive(Deserialize)]
    struct Published {
        draft: bool,
        prerelease: bool,
        assets: Vec<Asset>,
    }
    let repo = package.repo();
    let bytes = get(
        &format!("https://api.github.com/repos/{repo}/releases?per_page=24"),
        8_000_000,
    )?;
    let releases: Vec<Published> =
        serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    releases
        .into_iter()
        .filter(|release| !release.draft && !release.prerelease)
        .flat_map(|release| release.assets)
        .find(|asset| asset.approved_for(package))
        .ok_or_else(|| {
            format!(
                "No verified release asset is available for {}.",
                package.label()
            )
        })
}

impl Asset {
    fn approved_for(&self, dependency: Dependency) -> bool {
        dependency.accepts(&self.name)
            && asset_name(&self.name)
            && self.browser_download_url.starts_with(&format!(
                "https://github.com/{}/releases/download/",
                dependency.repo()
            ))
            && self.checksum().is_some()
            && self.size > 0
            && self.size <= 350_000_000
    }

    fn checksum(&self) -> Option<&str> {
        self.digest
            .as_deref()?
            .strip_prefix("sha256:")
            .filter(|value| value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
    }

    pub fn cache_path(&self, data: &Path) -> PathBuf {
        data.join("cache/dependencies").join(&self.name)
    }

    fn matches_file(&self, path: &Path) -> bool {
        std::fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.len() == self.size)
            && self.checksum().is_some_and(|expected| {
                platform::powershell(
                    "$ErrorActionPreference='Stop'; (Get-FileHash -LiteralPath $env:NGX_PATH_0 -Algorithm SHA256).Hash",
                    &[path],
                ).is_ok_and(|output| String::from_utf8_lossy(&output.stdout).trim().eq_ignore_ascii_case(expected))
            })
    }

    pub fn download(&self, data: &Path) -> Result<PathBuf, String> {
        self.checksum()
            .ok_or("The upstream SHA-256 digest is missing.")?;
        let target = self.cache_path(data);
        let parent = target.parent().ok_or("Invalid dependency cache.")?;
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        if self.matches_file(&target) {
            return Ok(target);
        }
        let temporary = parent.join(format!(
            ".{}-{}-{}.tmp",
            self.name,
            std::process::id(),
            DOWNLOAD_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let result = (|| {
            let output = curl(&self.browser_download_url, self.size)?
                .arg("--output")
                .arg(&temporary)
                .output()
                .map_err(|error| error.to_string())?;
            if !output.status.success() {
                return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
            }
            if std::fs::metadata(&temporary)
                .map_err(|error| error.to_string())?
                .len()
                != self.size
            {
                return Err("Archive size differs from the upstream release record.".into());
            }
            if !self.matches_file(&temporary) {
                return Err("Archive SHA-256 differs from the upstream release record.".into());
            }
            platform::replace(&temporary, &target).map_err(|error| error.to_string())?;
            Ok(target)
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(temporary);
        }
        result
    }
}
