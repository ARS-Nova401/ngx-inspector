use crate::{
    online::Component,
    platform,
    scan::{Api, Game},
    stage::Method,
};
use std::{
    collections::VecDeque,
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
pub struct Binary {
    pub kind: Option<Component>,
    pub label: &'static str,
    pub path: PathBuf,
    pub version: Option<String>,
}

#[derive(Clone, Default)]
pub struct Installation {
    pub api: Api,
    pub api_evidence: &'static str,
    pub machine: Option<u16>,
    pub binaries: Vec<Binary>,
    pub external_backup: bool,
    pub complete: bool,
}

impl Installation {
    pub fn architecture(&self) -> &'static str {
        match self.machine {
            Some(0x14c) => "32-bit x86",
            Some(0x8664) => "64-bit x64",
            _ => "Architecture unknown",
        }
    }

    pub fn stack(&self) -> Option<&'static str> {
        let has = |label| self.binaries.iter().any(|file| file.label == label);
        if has("DLSS5-Feeder") {
            Some("DLSS5-Feeder")
        } else if has("RenoDX neural add-on") {
            Some("RenoDX")
        } else if has("OptiScaler") && has("Neural Rendering") {
            Some("OptiScaler neural stack")
        } else if has("Neural Rendering") {
            Some("Neural Rendering runtime")
        } else {
            None
        }
    }

    pub fn recommend(&self, override_api: Api) -> Option<Method> {
        let api = if override_api == Api::Unknown {
            self.api
        } else {
            override_api
        };
        match api {
            Api::Dx9 => Some(Method::DgVoodoo),
            Api::Dx10 | Api::Dx11 | Api::Vulkan | Api::OpenGl => Some(Method::Feeder),
            Api::Dx12
                if self
                    .binaries
                    .iter()
                    .any(|file| file.kind == Some(Component::Sr)) =>
            {
                Some(Method::RenoDx)
            }
            Api::Dx12 => Some(Method::Feeder),
            Api::Unknown => None,
        }
    }

    pub fn dlls(&self, component: Component) -> impl Iterator<Item = &Binary> {
        self.binaries
            .iter()
            .filter(move |file| file.kind == Some(component))
    }
}

fn probe_api(imports: &[String], steam: Option<u32>) -> (Api, &'static str) {
    // The title database only covers games whose API is known when a runtime loads it dynamically.
    let known = match steam {
        Some(1761390) => Api::Dx11,
        Some(35140 | 35010) => Api::Dx9,
        Some(3280350 | 3489700) => Api::Dx12,
        _ => Api::Unknown,
    };
    let candidates = [
        ("d3d9.dll", Api::Dx9),
        ("d3d10.dll", Api::Dx10),
        ("d3d10_1.dll", Api::Dx10),
        ("d3d11.dll", Api::Dx11),
        ("d3d12.dll", Api::Dx12),
        ("d3d12core.dll", Api::Dx12),
        ("vulkan-1.dll", Api::Vulkan),
        ("opengl32.dll", Api::OpenGl),
    ];
    let mut matched = Vec::new();
    for (name, api) in candidates {
        if imports.iter().any(|value| value == name) && !matched.contains(&api) {
            matched.push(api);
        }
    }
    if known != Api::Unknown
        && (matched.is_empty() || matched.len() > 1 || matched.contains(&known))
    {
        return (
            known,
            if matched.contains(&known) {
                "Executable imports"
            } else {
                "Known Steam renderer"
            },
        );
    }
    match matched.as_slice() {
        [one] => (*one, "Executable imports"),
        _ => (Api::Unknown, "Graphics API requires confirmation"),
    }
}

fn component(name: &str) -> Option<(Option<Component>, &'static str)> {
    if let Some(kind) = Component::ALL.into_iter().find(|c| c.filename() == name) {
        return Some((Some(kind), kind.label()));
    }
    match name {
        "nvngx_dlssnr.dll" | "deep-fried-chicken-nvngx.dll" => Some((None, "Neural Rendering")),
        "optiscaler.dll" | "optiscaler.ini" => Some((None, "OptiScaler")),
        "dlss5-feed.addon32" | "dlss5-feed.addon64" | "dlss5-feed-helper.addon64" => {
            Some((None, "DLSS5-Feeder"))
        }
        "dlss5-feed-host64.exe" => Some((None, "Feeder x64 host")),
        "reshade.ini" => Some((None, "ReShade")),
        _ if name.starts_with("renodx-dlss5") && name.ends_with(".addon64") => {
            Some((None, "RenoDX neural add-on"))
        }
        _ => None,
    }
}

pub fn game(game: &Game, exe: &Path) -> Installation {
    let imports = pe_imports(exe).unwrap_or_default();
    let (api, api_evidence) = probe_api(&imports, game.steam_id);
    let mut out = Installation {
        api,
        api_evidence,
        machine: platform::pe_machine(exe).ok(),
        complete: true,
        ..Default::default()
    };
    let mut dirs = VecDeque::from([(game.root.clone(), 0)]);
    let mut visited = 0;
    while let Some((folder, depth)) = dirs.pop_front() {
        let entries = match fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(_) => {
                out.complete = false;
                continue;
            }
        };
        for entry in entries {
            visited += 1;
            if visited > 32_000 {
                out.complete = false;
                break;
            }
            let Ok(entry) = entry else {
                out.complete = false;
                continue;
            };
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let Ok(kind) = entry.file_type() else {
                out.complete = false;
                continue;
            };
            if kind.is_dir() {
                if matches!(
                    name.as_str(),
                    "_dlss5_backup" | "_dlss_backup" | "dlss5-swapper-backup"
                ) {
                    out.external_backup = true;
                    continue;
                }
                if depth < 10
                    && !name.contains("backup")
                    && !matches!(
                        name.as_str(),
                        "paks"
                            | "textures"
                            | "movies"
                            | "videos"
                            | "shadercache"
                            | "reshade-shaders"
                    )
                    && entry
                        .metadata()
                        .is_ok_and(|meta| !platform::is_reparse(&meta))
                {
                    if matches!(
                        name.as_str(),
                        "plugins" | "binaries" | "nvidia" | "dlss" | "streamline" | "host64"
                    ) {
                        dirs.push_front((entry.path(), depth + 1));
                    } else {
                        dirs.push_back((entry.path(), depth + 1));
                    }
                }
            } else if kind.is_file() {
                if let Some((kind, label)) = component(&name) {
                    let path = entry.path();
                    if out.binaries.len() < 96 {
                        let version = platform::file_version(&path);
                        out.binaries.push(Binary {
                            kind,
                            label,
                            path,
                            version,
                        });
                    } else {
                        out.complete = false;
                    }
                }
            }
        }
        if visited > 32_000 {
            break;
        }
    }
    let beside = exe.parent();
    out.binaries.sort_by(|a, b| {
        let rank = |p: &Path| (p.parent() != beside, p.components().count());
        rank(&a.path)
            .cmp(&rank(&b.path))
            .then_with(|| a.path.cmp(&b.path))
    });
    out
}

fn pe_imports(path: &Path) -> Option<Vec<String>> {
    fn read(file: &mut File, offset: u64, buf: &mut [u8]) -> Option<()> {
        file.seek(SeekFrom::Start(offset)).ok()?;
        file.read_exact(buf).ok()
    }
    fn u16_at(buf: &[u8], offset: usize) -> Option<u16> {
        Some(u16::from_le_bytes(
            buf.get(offset..offset + 2)?.try_into().ok()?,
        ))
    }
    fn u32_at(buf: &[u8], offset: usize) -> Option<u32> {
        Some(u32::from_le_bytes(
            buf.get(offset..offset + 4)?.try_into().ok()?,
        ))
    }
    let mut file = File::open(path).ok()?;
    let mut dos = [0; 64];
    read(&mut file, 0, &mut dos)?;
    if &dos[..2] != b"MZ" {
        return None;
    }
    let offset = u64::from(u32_at(&dos, 0x3c)?);
    let mut coff = [0; 24];
    read(&mut file, offset, &mut coff)?;
    if &coff[..4] != b"PE\0\0" {
        return None;
    }
    let section_count = usize::from(u16_at(&coff, 6)?);
    let size = usize::from(u16_at(&coff, 20)?);
    if section_count > 96 || !(96..=4096).contains(&size) {
        return None;
    }
    let mut headers = vec![0; size + section_count * 40];
    read(&mut file, offset + 24, &mut headers)?;
    let table = match u16_at(&headers, 0)? {
        0x10b => 96,
        0x20b => 112,
        _ => return None,
    };
    let resolve = |address: u32| -> Option<u64> {
        for section in headers[size..].chunks_exact(40) {
            let start = u32_at(section, 12)?;
            let raw_size = u32_at(section, 16)?;
            if let Some(delta) = address.checked_sub(start).filter(|delta| *delta < raw_size) {
                return Some(u64::from(u32_at(section, 20)?) + u64::from(delta));
            }
        }
        None
    };
    let mut names = Vec::new();
    for (directory, stride, name_offset) in [(1, 20, 12), (13, 32, 4)] {
        let index = table + directory * 8;
        if index + 8 > size {
            continue;
        }
        let Some(address) = u32_at(&headers, index)
            .filter(|rva| *rva != 0)
            .and_then(resolve)
        else {
            continue;
        };
        let count = (u32_at(&headers, index + 4)? as usize / stride).min(512);
        for i in 0..count {
            let mut descriptor = [0; 32];
            if read(
                &mut file,
                address + (i * stride) as u64,
                &mut descriptor[..stride],
            )
            .is_none()
            {
                break;
            }
            let rva = u32_at(&descriptor, name_offset)?;
            if rva == 0 {
                break;
            }
            if directory == 13 && u32_at(&descriptor, 0)? & 1 == 0 {
                continue;
            }
            let Some(name) = resolve(rva) else {
                continue;
            };
            if file.seek(SeekFrom::Start(name)).is_err() {
                continue;
            }
            let mut bytes = [0; 256];
            let length = file.read(&mut bytes).unwrap_or(0);
            let name = bytes[..length]
                .split(|b| *b == 0)
                .next()
                .unwrap_or_default();
            if let Ok(name) = std::str::from_utf8(name) {
                names.push(name.to_ascii_lowercase());
            }
        }
    }
    Some(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recommends_legacy_feeder_for_arkham_and_dx11_for_diva() {
        let (api, _) = probe_api(&["d3d9.dll".into()], Some(35140));
        let disk = Installation {
            api,
            machine: Some(0x14c),
            ..Default::default()
        };
        assert_eq!(
            disk.recommend(Api::Unknown).map(Method::label),
            Some("dgVoodoo2 + DLSS5-Feeder")
        );
        assert_eq!(probe_api(&["d3d11.dll".into()], Some(1761390)).0, Api::Dx11);
    }

    #[test]
    fn reports_external_neural_files_without_counting_a_backup() {
        let root = std::env::temp_dir().join(format!("ngx-probe-{}", std::process::id()));
        fs::create_dir_all(root.join("_DLSS5_Backup/originals")).unwrap();
        fs::create_dir_all(root.join("Binaries/Win64")).unwrap();
        let exe = root.join("Game.exe");
        fs::write(&exe, []).unwrap();
        fs::write(root.join("_DLSS5_Backup/originals/nvngx_dlssg.dll"), []).unwrap();
        fs::write(root.join("Binaries/Win64/nvngx_dlssnr.dll"), []).unwrap();
        fs::write(root.join("Binaries/Win64/renodx-dlss5.addon64"), []).unwrap();
        let record = crate::scan::manual_exe(exe.clone()).unwrap();
        let disk = game(&record, &exe);
        let _ = fs::remove_dir_all(&root);
        assert!(disk.external_backup);
        assert_eq!(disk.stack(), Some("RenoDX"));
        assert_eq!(disk.dlls(Component::Fg).count(), 0);
    }
}
