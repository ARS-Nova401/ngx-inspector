use crate::{
    online::{self, Component, Dependency},
    platform,
    scan::{Api, Game},
    stage::{self, Method, Payload},
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static STAGE_ID: AtomicU64 = AtomicU64::new(0);
const RESHADE_SETUP: &str = "ReShade_Setup_6.8.0_Addon.exe";
const HEADERS: &str = "https://raw.githubusercontent.com/crosire/reshade-shaders/fd0022170615ce0d8162d219bff07232fa6dd84f/Shaders";

pub fn automatic(method: Method, api: Api, machine: Option<u16>) -> bool {
    match (method, machine) {
        (Method::RenoDx, Some(0x8664)) => api == Api::Dx12,
        (Method::DgVoodoo, Some(0x14c | 0x8664)) => api == Api::Dx9,
        (Method::Feeder, Some(0x14c | 0x8664)) => {
            matches!(api, Api::Dx10 | Api::Dx11 | Api::Dx12 | Api::OpenGl)
        }
        _ => false,
    }
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(data: &Path) -> Result<Self, String> {
        let parent = data.join("cache/staging");
        fs::create_dir_all(&parent).map_err(|error| error.to_string())?;
        let path = parent.join(format!(
            "payload-{}-{}",
            std::process::id(),
            STAGE_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).map_err(|error| error.to_string())?;
        Ok(Self(path))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn unpack(
    archive: &Path,
    into: &Path,
    rules: &[(&str, &str)],
    self_extracting: bool,
) -> Result<(), String> {
    let recipe = into
        .parent()
        .ok_or("Missing staging folder.")?
        .join("recipe.json");
    let bytes = serde_json::to_vec(&(self_extracting, rules)).map_err(|error| error.to_string())?;
    platform::atomic_write(&recipe, &bytes).map_err(|error| error.to_string())?;
    // The destinations come from this source file only. Never use an archive member path as a destination.
    let script = r#"
        $ErrorActionPreference='Stop'
        Add-Type -AssemblyName System.IO.Compression
        $recipe=ConvertFrom-Json ([IO.File]::ReadAllText($env:NGX_PATH_2))
        $stream=[IO.File]::OpenRead($env:NGX_PATH_0)
        if ($recipe[0]) {
            $head=[byte[]]::new(30)
            $offsetFound=$false
            for ($offset=0; $offset -le $stream.Length-30; $offset+=512) {
                $stream.Position=$offset
                if ($stream.Read($head,0,$head.Length) -eq 30 -and
                    [BitConverter]::ToUInt32($head,0) -eq 0x04034b50 -and
                    [BitConverter]::ToUInt16($head,26) -gt 0) {
                    $stream.Position=$offset
                    $zipStream=[IO.MemoryStream]::new()
                    $stream.CopyTo($zipStream)
                    $stream.Dispose()
                    $zipStream.Position=0
                    $stream=$zipStream
                    $offsetFound=$true
                    break
                }
            }
            if (!$offsetFound) { $stream.Dispose(); throw 'The ReShade setup does not contain its expected archive.' }
        }
        $zip=[IO.Compression.ZipArchive]::new($stream,[IO.Compression.ZipArchiveMode]::Read)
        try {
            foreach ($rule in $recipe[1]) {
                $matchesInZip=@($zip.Entries | Where-Object { ($_.FullName -replace '\\','/') -match $rule[0] })
                if ($matchesInZip.Count -ne 1) { throw ('Required package member missing or ambiguous: '+$rule[1]) }
                $entry=$matchesInZip[0]
                if ($entry.Length -le 0 -or $entry.Length -gt 450000000) { throw ('Unexpected member size: '+$rule[1]) }
                $dest=Join-Path $env:NGX_PATH_1 $rule[1]
                [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($dest)) | Out-Null
                $input=$entry.Open()
                try {
                    $out=[IO.File]::Open($dest,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write)
                    try {
                        $buffer=[byte[]]::new(65536)
                        $written=[long]0
                        while (($count=$input.Read($buffer,0,$buffer.Length)) -gt 0) {
                            $written+=$count
                            if ($written -gt $entry.Length) { throw 'Archive member exceeds its declared length.' }
                            $out.Write($buffer,0,$count)
                        }
                        if ($written -ne $entry.Length) { throw 'Archive member ended early.' }
                    } finally { $out.Dispose() }
                } finally { $input.Dispose() }
            }
        } finally { $zip.Dispose() }
    "#;
    platform::powershell(script, &[archive, into, &recipe])?;
    Ok(())
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    platform::atomic_write(path, bytes).map_err(|error| error.to_string())
}

fn verify_reshade(path: &Path) -> Result<(), String> {
    platform::powershell(
        r#"
        $ErrorActionPreference='Stop'
        $check=Get-AuthenticodeSignature -LiteralPath $env:NGX_PATH_0
        if ($check.Status -ne 'Valid' -or
            $check.SignerCertificate.Thumbprint -ne '589690208A5E52FB96980C4A6698F50ACD47C49F') {
            throw ('ReShade setup signature did not match the publisher certificate: ' + $check.Status)
        }
        "#,
        &[path],
    )?;
    Ok(())
}

fn reshade(data: &Path, scratch: &Path) -> Result<PathBuf, String> {
    let path = data.join("cache/dependencies").join(RESHADE_SETUP);
    if path.is_file() && verify_reshade(&path).is_ok() {
        return Ok(path);
    }
    let bytes = online::get(
        &format!("https://reshade.me/downloads/{RESHADE_SETUP}"),
        55_000_000,
    )?;
    let checked = scratch.join(RESHADE_SETUP);
    write(&checked, &bytes)?;
    verify_reshade(&checked)?;
    write(&path, &bytes)?;
    Ok(path)
}

fn archive(data: &Path, package: Dependency) -> Result<PathBuf, String> {
    online::dependency_cached(data, package)?.download(data)
}

fn sr(data: &Path) -> Result<PathBuf, String> {
    let catalog = platform::read_bounded(&online::release_cache(data), 3_000_000)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<online::Releases>(&bytes).ok());
    let latest = |catalog: &online::Releases| {
        catalog
            .entries
            .iter()
            .find(|r| r.contains(Component::Sr))
            .map(|r| r.tag.clone())
    };
    let tag = match catalog.as_ref().and_then(latest) {
        Some(tag) => tag,
        None => {
            latest(&online::refresh(data)?).ok_or("No Windows Super Resolution SDK was found.")?
        }
    };
    if let Some(path) = online::cached(data, &tag, Component::Sr) {
        online::verify_nvidia(&path)?;
        Ok(path)
    } else {
        online::download(data, &tag, Component::Sr)
    }
}

fn settings(folder: &Path, bridge: bool, feeder: bool) -> Result<(), String> {
    let depth = u8::from(bridge);
    let config = format!(
        "[ADDON]\r\nAddonPath=.\\\r\n\r\n[DEPTH]\r\nDepthCopyBeforeClears={depth}\r\n\r\n[GENERAL]\r\nEffectSearchPaths=.\\reshade-shaders\\Shaders\\**\r\nTextureSearchPaths=.\\reshade-shaders\\Textures\\**\r\nPresetPath=.\\ReShadePreset.ini\r\n"
    );
    write(&folder.join("ReShade.ini"), config.as_bytes())?;
    if feeder {
        write(
            &folder.join("ReShadePreset.ini"),
            b"Techniques=DLSS5_Feed@DLSS5_Feed.fx\r\nTechniqueSorting=DLSS5_Feed@DLSS5_Feed.fx\r\n\r\n[DLSS5_Feed.fx]\r\nPreprocessorDefinitions=DLSS5_MV_PROVIDER=5\r\n",
        )?;
    }
    Ok(())
}

fn check_machine(path: &Path, expected: u16) -> Result<(), String> {
    if platform::pe_machine(path)? != expected {
        return Err(format!(
            "Unexpected binary architecture for {}.",
            path.display()
        ));
    }
    Ok(())
}

pub fn download(
    data: &Path,
    game: &Game,
    exe: &Path,
    method: Method,
    progress: impl Fn(&str),
) -> Result<Payload, String> {
    let machine = platform::pe_machine(exe)?;
    if !automatic(method, game.api, Some(machine)) {
        return Err("The selected renderer and method need a manually prepared package.".into());
    }
    let game_folder = exe
        .parent()
        .ok_or("Could not locate the game executable folder.")?;
    let scratch = Scratch::new(data)?;
    let package = scratch.0.join("package");
    fs::create_dir(&package).map_err(|error| error.to_string())?;
    let bridge = method == Method::DgVoodoo;
    let feeder = matches!(method, Method::Feeder | Method::DgVoodoo);
    let host = feeder && (machine == 0x14c || game.api == Api::Dx10);
    let consumer = if host {
        package.join("host64")
    } else {
        package.clone()
    };
    let proxy = if game.api == Api::OpenGl {
        "opengl32.dll"
    } else {
        "dxgi.dll"
    };
    let stage_proxy = package.join(proxy);

    progress("Fetching the signed ReShade add-on build");
    let setup = reshade(data, &scratch.0)?;
    let mut rules = vec![(
        if machine == 0x14c {
            r"^ReShade32\.dll$"
        } else {
            r"^ReShade64\.dll$"
        },
        proxy,
    )];
    if host {
        rules.push((r"^ReShade64\.dll$", "host64/dxgi.dll"));
    }
    unpack(&setup, &package, &rules, true)?;
    check_machine(&stage_proxy, machine)?;
    if host {
        check_machine(&consumer.join("dxgi.dll"), 0x8664)?;
    }

    progress("Fetching the RenoDX add-on and neural model");
    let reno = archive(data, Dependency::RenoDx)?;
    let model = archive(data, Dependency::NeuralModel)?;
    unpack(
        &reno,
        &consumer,
        &[(r"(?i)(^|/)renodx-dlss5\.addon64$", "renodx-dlss5.addon64")],
        false,
    )?;
    unpack(
        &model,
        &consumer,
        &[(r"(?i)(^|/)nvngx_dlssnr\.dll$", "nvngx_dlssnr.dll")],
        false,
    )?;
    check_machine(&consumer.join("renodx-dlss5.addon64"), 0x8664)?;
    check_machine(&consumer.join("nvngx_dlssnr.dll"), 0x8664)?;

    if host || !game_folder.join("nvngx_dlss.dll").is_file() {
        progress("Fetching NVIDIA DLSS Super Resolution");
        let dlss = sr(data)?;
        check_machine(&dlss, 0x8664)?;
        fs::copy(dlss, consumer.join("nvngx_dlss.dll")).map_err(|error| error.to_string())?;
    }

    if feeder {
        progress("Fetching DLSS5-Feeder and the ReShade shader headers");
        let feed = archive(data, Dependency::Feeder)?;
        let addon = if machine == 0x14c {
            "dlss5-feed.addon32"
        } else if host {
            "dlss5-feed-helper.addon64"
        } else {
            "dlss5-feed.addon64"
        };
        let pattern = format!(r"(?i)(^|/){}$", addon.replace('.', r"\."));
        let mut files = vec![
            (pattern.as_str(), addon),
            (
                r"(?i)(^|/)DLSS5_Feed\.fx$",
                "reshade-shaders/Shaders/DLSS5_Feed.fx",
            ),
        ];
        if host {
            files.push((
                r"(?i)(^|/)dlss5-feed-host64\.exe$",
                "host64/dlss5-feed-host64.exe",
            ));
        }
        unpack(&feed, &package, &files, false)?;
        check_machine(&package.join(addon), machine)?;
        if host {
            check_machine(&consumer.join("dlss5-feed-host64.exe"), 0x8664)?;
            settings(&consumer, false, false)?;
        }
        for header in ["ReShade.fxh", "ReShadeUI.fxh", "DrawText.fxh"] {
            let path = data.join("cache/reshade-headers").join(header);
            if !path.is_file() {
                let bytes = online::get(&format!("{HEADERS}/{header}"), 100_000)?;
                write(&path, &bytes)?;
            }
            fs::copy(&path, package.join("reshade-shaders/Shaders").join(header))
                .map_err(|error| error.to_string())?;
        }
    }

    if bridge {
        progress("Fetching the dgVoodoo2 DirectX 9 bridge");
        let dg = archive(data, Dependency::DgVoodoo)?;
        unpack(
            &dg,
            &package,
            &[(
                if machine == 0x14c {
                    r"(?i)^MS/x86/d3d9\.dll$"
                } else {
                    r"(?i)^MS/x64/d3d9\.dll$"
                },
                "d3d9.dll",
            )],
            false,
        )?;
        check_machine(&package.join("d3d9.dll"), machine)?;
        write(
            &package.join("dgVoodoo.conf"),
            b"[General]\r\nOutputAPI=d3d11_fl11_0\r\n\r\n[DirectX]\r\ndgVoodooWatermark=false\r\n",
        )?;
    }
    settings(&package, bridge, feeder)?;
    progress("Reviewing files and preparing the recovery journal");
    stage::prepare(&package, exe, method)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{Launcher, Risk};

    #[test]
    #[ignore = "Downloads the upstream package archives to a temporary directory"]
    fn builds_real_32_bit_dx9_payload() {
        let scratch = Scratch::new(&std::env::temp_dir().join("ngx-payload-test")).unwrap();
        let root = scratch.0.join("game");
        let exe = root.join("Game.exe");
        let mut pe = [0_u8; 70];
        pe[..2].copy_from_slice(b"MZ");
        pe[60] = 64;
        pe[64..68].copy_from_slice(b"PE\0\0");
        pe[68..70].copy_from_slice(&0x14c_u16.to_le_bytes());
        write(&exe, &pe).unwrap();
        let game = Game {
            title: "Test DX9 game".into(),
            root,
            executables: vec![exe.clone()],
            launcher: Launcher::Manual,
            steam_id: None,
            api: Api::Dx9,
            art: None,
            accent: None,
            risk: Risk::SinglePlayer,
            risk_source: String::new(),
        };
        let payload = download(&scratch.0, &game, &exe, Method::DgVoodoo, |step| {
            eprintln!("{step}")
        })
        .unwrap();
        assert!(payload
            .names
            .iter()
            .any(|name| name == "host64/dlss5-feed-host64.exe"));
        assert!(payload.names.iter().any(|name| name == "d3d9.dll"));
        assert!(payload
            .names
            .iter()
            .any(|name| name == "host64/nvngx_dlssnr.dll"));
        assert!(!game.root.join("d3d9.dll").exists());
    }
}
