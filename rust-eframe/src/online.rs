use crate::{platform, scan::Risk};
use serde::{Deserialize, Serialize};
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
}

impl Releases {
    pub fn due(&self) -> bool {
        now().saturating_sub(self.checked_at) >= WEEK
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn get(url: &str, max: usize) -> Result<Vec<u8>, String> {
    if !url.starts_with("https://") || url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("Enter a valid HTTPS URL.".into());
    }
    let output = platform::system_tool("curl.exe")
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
            "75",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-filesize",
        ])
        .arg(max.to_string())
        .args(["--user-agent", "ngx-inspector", "--url", url])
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
    let entries: Vec<_> = entries
        .into_iter()
        .filter(|item| !item.draft && !item.prerelease && valid_tag(&item.tag))
        .collect();
    if entries.is_empty() {
        return Err("The upstream response contains no stable SDK releases.".into());
    }
    let releases = Releases {
        checked_at: now(),
        entries,
    };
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

#[derive(Clone, Copy, PartialEq, Eq)]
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
    Ok(file)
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

#[derive(Clone, Deserialize, Serialize)]
pub struct Preset {
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub description: String,
}

pub fn presets(url: &str) -> Result<Vec<Preset>, String> {
    let bytes = get(url, 2_000_000)?;
    let mut entries: Vec<Preset> =
        serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    entries.retain(|entry| !entry.title.is_empty() && entry.url.starts_with("https://"));
    entries.truncate(500);
    Ok(entries)
}
