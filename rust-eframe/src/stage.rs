use crate::{
    online::{self, Component},
    platform,
    scan::{self, Api, Game, Risk},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    ffi::c_void,
    fs,
    path::{Component as PathComponent, Path, PathBuf},
};

const MAX_DLL: u64 = 110_000_000;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Method {
    #[default]
    RenoDx,
    OptiScaler,
    Feeder,
    Dxvk,
}

impl Method {
    pub const ALL: [Self; 4] = [Self::RenoDx, Self::OptiScaler, Self::Feeder, Self::Dxvk];
    pub fn label(self) -> &'static str {
        match self {
            Self::RenoDx => "RenoDX + ReShade",
            Self::OptiScaler => "OptiScaler DLSS-NR",
            Self::Feeder => "DLSS5-Feeder + ReShade",
            Self::Dxvk => "DXVK + DLSS5-Feeder",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Self::RenoDx => "DirectX 12 games with native DLSS. Prepare a ReShade proxy and the RenoDX neural add-on.",
            Self::OptiScaler => "Use the upstream DLSS-NR build and proxy configured for the game. API support varies by build.",
            Self::Feeder => "For games without native DLSS. Prepare ReShade, Feeder, a neural consumer and motion-vector shaders.",
            Self::Dxvk => "For legacy DirectX titles. Prepare DXVK with the correct architecture and a compatible Vulkan ReShade/Feeder setup.",
        }
    }

    pub fn suggested(api: Api) -> Self {
        match api {
            Api::Dx9 | Api::Dx10 => Self::Dxvk,
            Api::Dx11 | Api::Vulkan | Api::OpenGl => Self::Feeder,
            _ => Self::RenoDx,
        }
    }

    fn accepts(self, api: Api) -> bool {
        match self {
            Self::RenoDx => api == Api::Dx12,
            Self::OptiScaler => matches!(api, Api::Dx11 | Api::Dx12 | Api::Vulkan),
            Self::Feeder => matches!(api, Api::Dx11 | Api::Dx12 | Api::Vulkan | Api::OpenGl),
            Self::Dxvk => matches!(api, Api::Dx9 | Api::Dx10 | Api::Dx11),
        }
    }
}

pub const SOURCES: &[(&str, &str)] = &[
    ("ReShade", "https://reshade.me/"),
    (
        "DLSS5-Feeder",
        "https://github.com/jlrouzies-fr/DLSS5-Feeder/releases",
    ),
    ("RenoDX", "https://github.com/clshortfuse/renodx"),
    (
        "RenoDX neural add-on & runtime",
        "https://github.com/RankFTW/rhi-repo/releases",
    ),
    (
        "LumeniteFX",
        "https://github.com/umar-afzaal/LumeniteFX/tree/mainline",
    ),
    (
        "OptiScaler DLSS-NR",
        "https://github.com/jlrouzies-fr/OptiScaler-DLSSNR-PreSR-Multipass/releases",
    ),
    ("DXVK", "https://github.com/doitsujin/dxvk/releases"),
    ("Nexus Mods", "https://www.nexusmods.com/site/mods/222"),
];

#[derive(Default, Deserialize, Serialize)]
struct Manifest {
    files: BTreeMap<PathBuf, Record>,
}

#[derive(Clone, Deserialize, Serialize)]
struct Record {
    owner: String,
    installed_hash: String,
    original_hash: Option<String>,
    previous_hash: Option<String>,
}

#[derive(Default)]
pub struct Status {
    pub components: Vec<String>,
    pub mod_method: Option<String>,
    pub altered: bool,
}

struct Lock(*mut c_void);

#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(attributes: *const c_void, initial_owner: i32, name: *const u16)
        -> *mut c_void;
    fn WaitForSingleObject(handle: *mut c_void, timeout: u32) -> u32;
    fn CloseHandle(handle: *mut c_void) -> i32;
    fn ReleaseMutex(handle: *mut c_void) -> i32;
}

impl Lock {
    fn take(key: &str) -> Result<Self, String> {
        let name: Vec<_> = format!("Local\\ngx-inspector-{key}")
            .encode_utf16()
            .chain([0])
            .collect();
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if handle.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        if !matches!(unsafe { WaitForSingleObject(handle, 0) }, 0 | 0x80) {
            unsafe {
                CloseHandle(handle);
            }
            return Err("Another operation is using this game directory.".into());
        }
        Ok(Self(handle))
    }
}
impl Drop for Lock {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

fn leaf(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && path.components().all(|part| match part {
            PathComponent::Normal(name) => name.to_str().is_some_and(|s| {
                !s.ends_with(['.', ' '])
                    && !s.contains([':', '/', '\\'])
                    && !s.chars().any(char::is_control)
                    && !matches!(
                        s.split('.')
                            .next()
                            .unwrap_or("")
                            .to_ascii_lowercase()
                            .as_str(),
                        "con"
                            | "aux"
                            | "nul"
                            | "prn"
                            | "com1"
                            | "com2"
                            | "com3"
                            | "com4"
                            | "com5"
                            | "com6"
                            | "com7"
                            | "com8"
                            | "com9"
                            | "lpt1"
                            | "lpt2"
                            | "lpt3"
                            | "lpt4"
                            | "lpt5"
                            | "lpt6"
                            | "lpt7"
                            | "lpt8"
                            | "lpt9"
                    )
            }),
            _ => false,
        })
}

fn safe_target(root: &Path, relative: &Path) -> Result<PathBuf, String> {
    if !leaf(relative) {
        return Err(format!("Unsafe file path: {}", relative.display()));
    }
    let mut path = root.to_owned();
    for piece in relative.components() {
        path.push(piece.as_os_str());
        match fs::symlink_metadata(&path) {
            Ok(meta) if platform::is_reparse(&meta) => {
                return Err(format!("Reparse point encountered: {}", path.display()))
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(path)
}

struct Directory {
    target: PathBuf,
    journal: PathBuf,
    manifest: Manifest,
    _lock: Lock,
}

impl Directory {
    fn open(data: &Path, exe: &Path) -> Result<Self, String> {
        let parent = exe.parent().ok_or("Missing game directory.")?;
        let target = parent.canonicalize().map_err(|error| error.to_string())?;
        let key = platform::sha256(scan::path_key(&target).as_bytes())?;
        let lock = Lock::take(&key)?;
        let journal = data.join("transactions").join(key);
        let manifest = match platform::read_bounded(&journal.join("files.json"), 4_000_000) {
            Ok(data) => {
                serde_json::from_slice::<Manifest>(&data).map_err(|error| error.to_string())?
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Manifest::default(),
            Err(error) => return Err(error.to_string()),
        };
        if manifest.files.keys().any(|entry| !leaf(entry)) {
            return Err("Invalid recovery journal paths.".into());
        }
        Ok(Self {
            target,
            journal,
            manifest,
            _lock: lock,
        })
    }

    fn save(&self) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(&self.manifest).map_err(|error| error.to_string())?;
        platform::atomic_write(&self.journal.join("files.json"), &bytes)
            .map_err(|error| error.to_string())
    }

    fn backup(&self, relative: &Path) -> Result<PathBuf, String> {
        safe_target(&self.journal.join("original"), relative)
    }

    fn inspect(&self) -> Result<Status, String> {
        let mut status = Status::default();
        for (path, file) in &self.manifest.files {
            status.altered |= hash_file(&safe_target(&self.target, path)?)?.as_deref()
                != Some(&file.installed_hash);
            if file.owner.starts_with("SDK ") {
                status
                    .components
                    .push(format!("{} · {}", path.display(), file.owner));
            } else {
                status.mod_method = Some(file.owner.clone());
            }
        }
        Ok(status)
    }

    fn install(
        &mut self,
        files: BTreeMap<PathBuf, Vec<u8>>,
        owner: &str,
        official: bool,
    ) -> Result<(), String> {
        if files.is_empty() {
            return Err("The selected package contains no recognized files.".into());
        }
        let mut records = BTreeMap::new();
        for (relative, bytes) in &files {
            let path = safe_target(&self.target, relative)?;
            let previous_hash = hash_file(&path)?;
            let key = scan::path_key(relative);
            if self
                .manifest
                .files
                .keys()
                .any(|old| scan::path_key(old) == key && old != relative)
            {
                return Err(format!(
                    "Path casing differs from the managed file {}.",
                    relative.display()
                ));
            }
            let original_hash = if let Some(record) = self.manifest.files.get(relative) {
                if !official
                    || !record.owner.starts_with("SDK ")
                    || !matches_record(record, previous_hash.as_deref())
                {
                    return Err(format!("{} conflicts with an existing override or changed file. Review or restore it first.", relative.display()));
                }
                record.original_hash.clone()
            } else if let Some(hash) = &previous_hash {
                if !official {
                    return Err(format!("{} already exists. Move existing mod files yourself before installing this package.", relative.display()));
                }
                let original =
                    platform::read_bounded(&path, MAX_DLL).map_err(|error| error.to_string())?;
                if platform::sha256(&original)? != *hash {
                    return Err("The game DLL changed while being backed up.".into());
                }
                platform::atomic_write(&self.backup(relative)?, &original)
                    .map_err(|error| error.to_string())?;
                Some(hash.clone())
            } else {
                if official {
                    return Err(
                        "The selected game directory has no existing DLL to replace.".into(),
                    );
                }
                None
            };
            records.insert(
                relative.clone(),
                Record {
                    owner: owner.to_owned(),
                    installed_hash: platform::sha256(bytes)?,
                    original_hash,
                    previous_hash,
                },
            );
        }
        self.manifest.files.extend(records);
        self.save()?;
        for (relative, bytes) in &files {
            let install = (|| {
                let path = safe_target(&self.target, relative)?;
                let record = &self.manifest.files[relative];
                if hash_file(&path)? != record.previous_hash {
                    return Err(format!(
                        "{} changed during installation.",
                        relative.display()
                    ));
                }
                platform::atomic_write(&path, bytes).map_err(|error| error.to_string())
            })();
            if let Err(error) = install {
                return Err(format!(
                    "{error} The recovery journal is available under Restore files."
                ));
            }
        }
        Ok(())
    }

    fn restore(&mut self) -> Result<(), String> {
        let mut originals = BTreeMap::new();
        for (relative, record) in &self.manifest.files {
            let path = safe_target(&self.target, relative)?;
            let hash = hash_file(&path)?;
            if hash == record.original_hash {
                continue;
            }
            if !matches_record(record, hash.as_deref()) {
                return Err(format!(
                    "{} was changed outside ngx-inspector. No files restored. Recovery files: {}",
                    path.display(),
                    self.journal.display()
                ));
            }
            let original = if let Some(want) = &record.original_hash {
                let original = platform::read_bounded(&self.backup(relative)?, MAX_DLL)
                    .map_err(|error| error.to_string())?;
                if platform::sha256(&original)? != *want {
                    return Err("The original backup did not pass verification.".into());
                }
                Some(original)
            } else {
                None
            };
            originals.insert(relative.clone(), original);
        }
        for (relative, original) in originals {
            let path = safe_target(&self.target, &relative)?;
            let hash = hash_file(&path)?;
            if hash == self.manifest.files[&relative].original_hash {
                continue;
            }
            if !matches_record(&self.manifest.files[&relative], hash.as_deref()) {
                return Err(format!(
                    "{} changed during recovery. The journal was kept.",
                    path.display()
                ));
            }
            if let Some(bytes) = original {
                platform::atomic_write(&path, &bytes).map_err(|error| error.to_string())?;
            } else {
                fs::remove_file(&path).map_err(|error| error.to_string())?;
            }
        }
        self.manifest.files.clear();
        self.save()
    }
}

fn hash_file(path: &Path) -> Result<Option<String>, String> {
    match platform::read_bounded(path, MAX_DLL) {
        Ok(bytes) => Ok(Some(platform::sha256(&bytes)?)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

fn matches_record(record: &Record, value: Option<&str>) -> bool {
    value == Some(record.installed_hash.as_str())
        || value == record.previous_hash.as_deref()
        || value == record.original_hash.as_deref()
}

fn validate(game: &Game, exe: &Path, confirmed: bool) -> Result<(), String> {
    if !confirmed {
        return Err("Complete both offline confirmations before changing game files.".into());
    }
    let root = game
        .root
        .canonicalize()
        .map_err(|error| error.to_string())?;
    let actual = exe.canonicalize().map_err(|error| error.to_string())?;
    if !actual.starts_with(&root) || !game.executables.iter().any(|candidate| candidate == exe) {
        return Err("Choose an executable registered for this game.".into());
    }
    if game.safety() == Risk::Online
        || game
            .steam_id
            .is_some_and(|id| online::steam_risk(id).is_ok_and(|(risk, _)| risk == Risk::Online))
    {
        return Err("Game file overrides are blocked for multiplayer or anti-cheat titles.".into());
    }
    if platform::process_running(exe)? {
        return Err("Close the game before changing its files.".into());
    }
    Ok(())
}

pub fn inspect(data: &Path, exe: &Path) -> Result<Status, String> {
    Directory::open(data, exe)?.inspect()
}

pub fn restore(data: &Path, exe: &Path) -> Result<Status, String> {
    if platform::process_running(exe)? {
        return Err("Close the game before restoring its files.".into());
    }
    let mut directory = Directory::open(data, exe)?;
    directory.restore()?;
    directory.inspect()
}

pub fn swap(
    data: &Path,
    game: &Game,
    exe: &Path,
    tag: &str,
    component: Component,
    confirmed: bool,
) -> Result<Status, String> {
    validate(game, exe, confirmed)?;
    let source = online::cached(data, tag, component)
        .ok_or("Download this release to the local cache first.")?;
    online::verify_nvidia(&source)?;
    let bytes = platform::read_bounded(&source, MAX_DLL).map_err(|error| error.to_string())?;
    let mut directory = Directory::open(data, exe)?;
    directory.install(
        BTreeMap::from([(PathBuf::from(component.filename()), bytes)]),
        &format!("SDK {tag}"),
        true,
    )?;
    directory.inspect()
}

fn allowed(path: &Path) -> bool {
    if !leaf(path) {
        return false;
    }
    let slash = path
        .to_string_lossy()
        .to_ascii_lowercase()
        .replace('\\', "/");
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if slash.starts_with("reshade-shaders/") {
        return [
            "fx", "fxh", "png", "jpg", "jpeg", "dds", "bmp", "ini", "cube",
        ]
        .contains(&ext.as_str());
    }
    if slash.starts_with("host64/") {
        return [
            "dlss5-feed-host64.exe",
            "d3d12core.dll",
            "nvngx_dlssnr.dll",
            "nvngx_dlss.dll",
            "_nvngx.dll",
            "renodx-dlss5.addon64",
        ]
        .iter()
        .any(|file| slash == format!("host64/{file}"));
    }
    if path.components().count() != 1 {
        return false;
    }
    matches!(
        slash.as_str(),
        "dxgi.dll"
            | "d3d9.dll"
            | "d3d10.dll"
            | "d3d10core.dll"
            | "d3d11.dll"
            | "d3d12.dll"
            | "opengl32.dll"
            | "vulkan-1.dll"
            | "reshade64.dll"
            | "reshade32.dll"
            | "winmm.dll"
            | "version.dll"
            | "optiscaler.dll"
            | "nvngx_dlssnr.dll"
            | "nvngx_dlss.dll"
            | "dlss5-feed.addon64"
            | "dlss5-feed.addon32"
            | "dlss5-feed-helper.addon64"
            | "deep-fried-chicken.addon64"
            | "deep-fried-chicken-nvngx.dll"
            | "deep-fried-chicken.cfg"
            | "reshade.ini"
            | "optiscaler.ini"
            | "dlss5-feed.ini"
            | "dxvk.conf"
            | "reshadepreset.ini"
    ) || (slash.starts_with("renodx-dlss5") && ext == "addon64")
}

pub struct Payload {
    files: BTreeMap<PathBuf, Vec<u8>>,
    pub names: Vec<String>,
}

pub fn prepare(source: &Path, exe: &Path, method: Method) -> Result<Payload, String> {
    let source = source.canonicalize().map_err(|error| error.to_string())?;
    let target = exe
        .parent()
        .ok_or("Missing game directory.")?
        .canonicalize()
        .map_err(|error| error.to_string())?;
    if source.starts_with(&target) || target.starts_with(&source) {
        return Err("Choose a separate folder containing the unpacked payload.".into());
    }
    let mut pending = vec![source.clone()];
    let mut files = BTreeMap::new();
    let mut names = Vec::new();
    let mut visited = 0;
    let mut seen = std::collections::BTreeSet::new();
    let mut total = 0;
    while let Some(folder) = pending.pop() {
        for entry in fs::read_dir(folder).map_err(|error| error.to_string())? {
            let entry = entry.map_err(|error| error.to_string())?;
            visited += 1;
            if visited > 2500 {
                return Err("Package contains too many files.".into());
            }
            let path = entry.path();
            let relative = path
                .strip_prefix(&source)
                .map_err(|error| error.to_string())?
                .to_owned();
            let meta = fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
            if !leaf(&relative) || platform::is_reparse(&meta) {
                return Err("Package contains an unsafe path or link.".into());
            }
            if meta.is_dir() {
                let first = relative
                    .components()
                    .next()
                    .unwrap()
                    .as_os_str()
                    .to_string_lossy()
                    .to_ascii_lowercase();
                if matches!(first.as_str(), "reshade-shaders" | "host64")
                    && relative.components().count() < 10
                {
                    pending.push(path);
                }
                continue;
            }
            if !meta.is_file() || !allowed(&relative) {
                continue;
            }
            let key = scan::path_key(&relative).replace('\\', "/");
            if !seen.insert(key.clone()) {
                return Err("Package has duplicate Windows paths.".into());
            }
            let content =
                platform::read_bounded(&path, MAX_DLL).map_err(|error| error.to_string())?;
            total += content.len();
            if total > 350_000_000 {
                return Err("Package exceeds the 350 MB staging limit.".into());
            }
            names.push(key);
            files.insert(relative, content);
        }
    }
    let has = |file: &str| names.iter().any(|name| name == file);
    let proxy = [
        "dxgi.dll",
        "d3d9.dll",
        "d3d11.dll",
        "opengl32.dll",
        "vulkan-1.dll",
        "reshade64.dll",
        "reshade32.dll",
    ]
    .into_iter()
    .any(has);
    let reno = names
        .iter()
        .any(|name| name.starts_with("renodx-dlss5") && name.ends_with(".addon64"));
    let opti = ["winmm.dll", "version.dll", "dxgi.dll", "opengl32.dll"]
        .into_iter()
        .any(has)
        && has("optiscaler.ini");
    let chicken = has("deep-fried-chicken.addon64")
        && has("deep-fried-chicken-nvngx.dll")
        && has("deep-fried-chicken.cfg");
    let feeder = [
        "dlss5-feed.addon64",
        "dlss5-feed.addon32",
        "dlss5-feed-helper.addon64",
    ]
    .into_iter()
    .any(has)
        && names.iter().any(|name| name.ends_with("/dlss5_feed.fx"));
    let model = has("nvngx_dlssnr.dll") || has("host64/nvngx_dlssnr.dll");
    let ready = match method {
        Method::RenoDx => proxy && reno && model,
        Method::OptiScaler => opti && model,
        Method::Feeder => proxy && feeder && ((model && (opti || reno)) || chicken),
        Method::Dxvk => {
            feeder
                && has("dxgi.dll")
                && (has("d3d9.dll") || has("d3d11.dll"))
                && ((model && (opti || reno)) || chicken)
        }
    };
    if !ready {
        return Err(format!(
            "Required files for {} are missing. Review the upstream package instructions.",
            method.label()
        ));
    }
    names.sort();
    Ok(Payload { files, names })
}

pub fn install(
    data: &Path,
    game: &Game,
    exe: &Path,
    method: Method,
    payload: Payload,
    rtx50: bool,
    confirmed: bool,
) -> Result<Status, String> {
    validate(game, exe, confirmed)?;
    if !rtx50 {
        return Err(
            "A detected RTX 50 Series GPU is required for this neural rendering path.".into(),
        );
    }
    if !method.accepts(game.api) {
        return Err("The selected method does not match the configured graphics API.".into());
    }
    let mut directory = Directory::open(data, exe)?;
    if directory
        .manifest
        .files
        .values()
        .any(|record| !record.owner.starts_with("SDK "))
    {
        return Err("Restore the managed neural package before installing another one.".into());
    }
    directory.install(payload.files, method.label(), false)?;
    directory.inspect()
}
