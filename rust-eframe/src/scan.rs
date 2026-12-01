use crate::platform;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Launcher {
    Steam,
    Epic,
    Xbox,
    BattleNet,
    Gog,
    Ea,
    Ubisoft,
    Manual,
}

impl Launcher {
    pub const ALL: [Self; 8] = [
        Self::Steam,
        Self::Epic,
        Self::Xbox,
        Self::BattleNet,
        Self::Gog,
        Self::Ea,
        Self::Ubisoft,
        Self::Manual,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Steam => "Steam",
            Self::Epic => "Epic Games",
            Self::Xbox => "Xbox",
            Self::BattleNet => "Battle.net",
            Self::Gog => "GOG",
            Self::Ea => "EA app",
            Self::Ubisoft => "Ubisoft",
            Self::Manual => "Manual",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum Api {
    #[default]
    Unknown,
    Dx9,
    Dx10,
    Dx11,
    Dx12,
    Vulkan,
    OpenGl,
}

impl Api {
    pub const ALL: [Self; 7] = [
        Self::Unknown,
        Self::Dx9,
        Self::Dx10,
        Self::Dx11,
        Self::Dx12,
        Self::Vulkan,
        Self::OpenGl,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "API unknown",
            Self::Dx9 => "DirectX 9",
            Self::Dx10 => "DirectX 10",
            Self::Dx11 => "DirectX 11",
            Self::Dx12 => "DirectX 12",
            Self::Vulkan => "Vulkan",
            Self::OpenGl => "OpenGL",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Risk {
    #[default]
    Unknown,
    Online,
    SinglePlayer,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    pub title: String,
    pub root: PathBuf,
    pub executables: Vec<PathBuf>,
    pub launcher: Launcher,
    pub steam_id: Option<u32>,
    #[serde(default)]
    pub api: Api,
    #[serde(default)]
    pub art: Option<PathBuf>,
    #[serde(default)]
    pub accent: Option<[u8; 3]>,
    #[serde(default)]
    pub risk: Risk,
    #[serde(default)]
    pub risk_source: String,
}

impl Game {
    pub fn id(&self) -> String {
        path_key(&self.root)
    }
    pub fn anti_cheat(&self) -> Option<&'static str> {
        named_anti_cheat(&self.risk_source).or_else(|| title_anti_cheat(&self.title, self.steam_id))
    }
    pub fn safety(&self) -> Risk {
        if self.risk == Risk::Online
            || title_anti_cheat(&self.title, self.steam_id).is_some()
            || local_risk(&self.root).is_some()
        {
            Risk::Online
        } else {
            self.risk
        }
    }
}

pub fn path_key(path: &Path) -> String {
    let path = path.to_string_lossy().replace('/', "\\");
    let path = if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else {
        path.trim_start_matches(r"\\?\").to_owned()
    };
    path.trim_end_matches('\\').to_lowercase()
}

pub fn directory_key(path: &Path) -> String {
    path.canonicalize()
        .map_or_else(|_| path_key(path), |p| path_key(&p))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScanRoot {
    pub path: PathBuf,
    pub launcher: Launcher,
}

pub fn already_scanned(path: &Path, custom: &[PathBuf], launcher: &[ScanRoot]) -> bool {
    let key = directory_key(path);
    custom.iter().any(|root| directory_key(root) == key)
        || launcher.iter().any(|root| directory_key(&root.path) == key)
}

fn exists_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !platform::is_reparse(&m))
}

fn entries(path: &Path) -> impl Iterator<Item = fs::DirEntry> {
    fs::read_dir(path)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
}

fn clean_folder(value: &str) -> Option<&str> {
    let path = Path::new(value);
    (path.components().count() == 1
        && matches!(
            path.components().next(),
            Some(std::path::Component::Normal(_))
        ))
    .then_some(value)
}

fn relative_child(parent: &Path, path: &Path) -> bool {
    path.starts_with(parent) && path != parent
}

fn valid_exe(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        && fs::symlink_metadata(path)
            .is_ok_and(|meta| meta.is_file() && !platform::is_reparse(&meta))
}

fn executables(root: &Path, title: &str) -> Vec<PathBuf> {
    let mut pending = VecDeque::from([(root.to_owned(), 0)]);
    let mut found = Vec::new();
    let mut visited = 0;
    let title: String = title
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase();
    while let Some((folder, depth)) = pending.pop_front() {
        for entry in entries(&folder) {
            visited += 1;
            if visited > 8000 {
                break;
            }
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir()
                && depth < 7
                && ![
                    "assets",
                    "textures",
                    "pak",
                    "paks",
                    "videos",
                    "movies",
                    "sounds",
                    "docs",
                    "resources",
                ]
                .contains(&name.as_str())
                && exists_dir(&path)
                && ![
                    "redistributable",
                    "_commonredist",
                    "crash",
                    "installer",
                    "easyanticheat",
                    "battleye",
                    "uninstall",
                    "shadercache",
                    "reshade-shaders",
                    ".git",
                ]
                .iter()
                .any(|word| name.contains(word))
            {
                if matches!(
                    name.as_str(),
                    "bin" | "binaries" | "win64" | "win32" | "x64"
                ) {
                    pending.push_front((path, depth + 1));
                } else {
                    pending.push_back((path, depth + 1));
                }
            } else if kind.is_file()
                && valid_exe(&path)
                && ![
                    "crash",
                    "unins",
                    "redist",
                    "setup",
                    "diagnostic",
                    "anticheat",
                    "reporter",
                    "unitycrash",
                    "dotnet",
                    "cefsubprocess",
                ]
                .iter()
                .any(|word| name.contains(word))
            {
                let key: String = name
                    .trim_end_matches(".exe")
                    .chars()
                    .filter(char::is_ascii_alphanumeric)
                    .collect();
                let score = if !title.is_empty() && key == title {
                    200
                } else {
                    0
                } + if name.contains("-shipping") { 150 } else { 0 }
                    + if name.contains("launcher") { -150 } else { 0 }
                    + (10 - depth);
                let bytes = entry.metadata().map_or(0, |item| item.len());
                found.push((score, bytes, path));
            }
        }
        if visited > 8000 {
            break;
        }
    }
    found.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));
    found
        .into_iter()
        .take(32)
        .map(|(_, _, path)| path)
        .collect()
}

pub fn manual_exe(exe: PathBuf) -> Result<Game, String> {
    if !valid_exe(&exe) {
        return Err("Select an existing .exe file.".into());
    }
    let root = exe.parent().ok_or("Executable has no folder.")?.to_owned();
    let title = exe
        .file_stem()
        .and_then(|value| value.to_str())
        .ok_or("Invalid executable name.")?
        .to_owned();
    make_game(root, title, Launcher::Manual, None, vec![exe])
        .ok_or("Could not register the executable.".into())
}

fn make_game(
    root: PathBuf,
    title: String,
    launcher: Launcher,
    steam_id: Option<u32>,
    executables: Vec<PathBuf>,
) -> Option<Game> {
    if executables.is_empty() {
        return None;
    }
    let evidence = known_online(&title, steam_id).or_else(|| risk_markers(&root, 2, 1024));
    Some(Game {
        title,
        root,
        launcher,
        steam_id,
        executables,
        art: None,
        accent: None,
        api: Api::Unknown,
        risk: if evidence.is_some() {
            Risk::Online
        } else {
            Risk::Unknown
        },
        risk_source: evidence.unwrap_or_default(),
    })
}

fn title_anti_cheat(title: &str, id: Option<u32>) -> Option<&'static str> {
    let title = title.to_ascii_lowercase();
    match id {
        Some(730 | 440 | 570 | 10 | 240) => return Some("Valve Anti-Cheat (VAC)"),
        Some(1172470 | 1245620) => return Some("Easy Anti-Cheat"),
        Some(1085660) => return Some("BattlEye"),
        Some(1938090) => return Some("RICOCHET Anti-Cheat"),
        Some(2357570) => return Some("Blizzard Defense Matrix"),
        _ => {}
    }
    [
        ("counter-strike", "Valve Anti-Cheat (VAC)"),
        ("fortnite", "Easy Anti-Cheat / BattlEye"),
        ("valorant", "Riot Vanguard"),
        ("league of legends", "Riot Vanguard"),
        ("overwatch", "Blizzard Defense Matrix"),
        ("destiny 2", "BattlEye"),
        ("call of duty", "RICOCHET Anti-Cheat"),
        ("elden ring", "Easy Anti-Cheat"),
        ("apex legends", "Easy Anti-Cheat"),
    ]
    .into_iter()
    .find_map(|(name, protection)| title.contains(name).then_some(protection))
}

fn known_online(title: &str, id: Option<u32>) -> Option<String> {
    if let Some(protection) = title_anti_cheat(title, id) {
        return Some(format!("Title match: {protection}"));
    }
    let title = title.to_ascii_lowercase();
    (matches!(id, Some(2488620 | 236390))
        || ["war thunder", "diablo iv"]
            .iter()
            .any(|word| title.contains(word)))
    .then(|| "Known multiplayer title".into())
}

fn named_anti_cheat(evidence: &str) -> Option<&'static str> {
    let evidence = evidence.to_ascii_lowercase();
    [
        ("easy anti-cheat / battleye", "Easy Anti-Cheat / BattlEye"),
        ("easyanticheat", "Easy Anti-Cheat"),
        ("easy anti-cheat", "Easy Anti-Cheat"),
        ("battleye", "BattlEye"),
        ("beservice", "BattlEye"),
        ("bedaisy", "BattlEye"),
        ("vgk.sys", "Riot Vanguard"),
        ("vgc.exe", "Riot Vanguard"),
        ("riot vanguard", "Riot Vanguard"),
        ("valve anti-cheat", "Valve Anti-Cheat (VAC)"),
        ("faceit", "FACEIT Anti-Cheat"),
        ("eaanticheat", "EA Javelin Anticheat"),
        ("eaaanticheat", "EA Javelin Anticheat"),
        ("ea javelin", "EA Javelin Anticheat"),
        ("xigncode", "XIGNCODE3"),
        ("gameguard", "nProtect GameGuard"),
        ("equ8", "EQU8"),
        ("ricochet", "RICOCHET Anti-Cheat"),
        ("defense matrix", "Blizzard Defense Matrix"),
    ]
    .into_iter()
    .find_map(|(marker, protection)| evidence.contains(marker).then_some(protection))
}

pub fn local_risk(root: &Path) -> Option<String> {
    risk_markers(root, 5, 20_000)
}

fn risk_markers(root: &Path, max_depth: usize, max_entries: usize) -> Option<String> {
    const MARKERS: &[&str] = &[
        "easyanticheat",
        "battleye",
        "beservice",
        "bedaisy",
        "start_protected_game",
        "vgk.sys",
        "vgc.exe",
        "faceit",
        "eaanticheat",
        "eaaanticheat",
        "xigncode",
        "gameguard",
        "equ8",
        "ricochet",
    ];
    let mut pending = VecDeque::from([(root.to_owned(), 0)]);
    let mut visited = 0;
    while let Some((folder, depth)) = pending.pop_front() {
        for entry in entries(&folder) {
            visited += 1;
            if visited > max_entries {
                return None;
            }
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if MARKERS.iter().any(|marker| name.contains(marker)) {
                let label = named_anti_cheat(&name).unwrap_or("Unidentified anti-cheat");
                return Some(format!(
                    "Local marker: {label} ({})",
                    entry.file_name().to_string_lossy()
                ));
            }
            if depth < max_depth
                && entry.file_type().is_ok_and(|kind| kind.is_dir())
                && exists_dir(&entry.path())
            {
                pending.push_back((entry.path(), depth + 1));
            }
        }
    }
    None
}

pub fn manual_dir(path: PathBuf) -> Vec<Game> {
    let mut games = Vec::new();
    let root_title = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("Custom applications")
        .to_owned();
    let root_exes = executables(&path, &root_title);
    if root_exes
        .iter()
        .any(|exe| exe.parent() == Some(path.as_path()))
        || entries(&path).any(|e| {
            ["binaries", "bin", "engine", "win64", "content"].contains(
                &e.file_name()
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .as_str(),
            )
        })
    {
        if let Some(game) = make_game(path, root_title, Launcher::Manual, None, root_exes) {
            games.push(game);
        }
    } else {
        scan_children(&mut games, &path, Launcher::Manual, false);
        if games.is_empty() {
            if let Some(game) = make_game(path, root_title, Launcher::Manual, None, root_exes) {
                games.push(game);
            }
        }
    }
    games
}

fn scan_children(games: &mut Vec<Game>, root: &Path, launcher: Launcher, xbox: bool) {
    for entry in entries(root).take(512) {
        let title = entry.file_name().to_string_lossy().to_string();
        let folder = if xbox {
            entry.path().join("Content")
        } else {
            entry.path()
        };
        if !exists_dir(&folder) {
            continue;
        }
        let executables = executables(&folder, &title);
        if let Some(game) = make_game(folder, title, launcher, None, executables) {
            games.push(game);
        }
    }
}

#[derive(Debug)]
enum Vdf {
    Text(String),
    Map(BTreeMap<String, Vdf>),
}

impl Vdf {
    fn get(&self, key: &str) -> Option<&Self> {
        if let Self::Map(map) = self {
            map.get(&key.to_ascii_lowercase())
        } else {
            None
        }
    }

    fn text(&self) -> Option<&str> {
        if let Self::Text(value) = self {
            Some(value)
        } else {
            None
        }
    }
}

fn vdf_parse(raw: &str) -> Option<Vdf> {
    fn tokens(raw: &str) -> Vec<String> {
        let mut chars = raw.chars().peekable();
        let mut result = Vec::new();
        while let Some(c) = chars.next() {
            match c {
                '{' | '}' => result.push(c.to_string()),
                '"' => {
                    let mut token = String::new();
                    while let Some(c) = chars.next() {
                        if c == '"' {
                            break;
                        }
                        if c == '\\' && matches!(chars.peek(), Some('\\' | '"')) {
                            token.push(chars.next().unwrap());
                        } else {
                            token.push(c);
                        }
                    }
                    result.push(token);
                }
                '/' if chars.peek() == Some(&'/') => {
                    for char in chars.by_ref() {
                        if char == '\n' {
                            break;
                        }
                    }
                }
                _ => {}
            }
        }
        result
    }
    fn map(tokens: &[String], cursor: &mut usize, depth: usize) -> Option<Vdf> {
        if depth > 16 {
            return None;
        }
        let mut out = BTreeMap::new();
        while *cursor < tokens.len() {
            let key = &tokens[*cursor];
            *cursor += 1;
            if key == "}" {
                return Some(Vdf::Map(out));
            }
            let val = tokens.get(*cursor)?;
            *cursor += 1;
            let value = if val == "{" {
                map(tokens, cursor, depth + 1)?
            } else {
                Vdf::Text(val.clone())
            };
            out.insert(key.to_ascii_lowercase(), value);
        }
        (depth == 0).then_some(Vdf::Map(out))
    }
    map(&tokens(raw), &mut 0, 0)
}

fn read_vdf(path: &Path) -> Option<Vdf> {
    vdf_parse(&String::from_utf8_lossy(
        &platform::read_bounded(path, 4_000_000).ok()?,
    ))
}

fn steam(roots: &[PathBuf], mut found: impl FnMut(Game)) -> Vec<ScanRoot> {
    let mut libraries = BTreeMap::new();
    for root in roots {
        libraries.insert(path_key(root), root.clone());
        if let Some(folders) = read_vdf(&root.join("steamapps/libraryfolders.vdf")) {
            if let Some(Vdf::Map(map)) = folders.get("libraryfolders") {
                for (id, value) in map {
                    if id.parse::<u32>().is_err() {
                        continue;
                    }
                    if let Some(path) = value
                        .get("path")
                        .and_then(Vdf::text)
                        .or_else(|| value.text())
                    {
                        let path = PathBuf::from(path);
                        libraries.insert(path_key(&path), path);
                    }
                }
            }
        }
    }
    let mut scanned = Vec::new();
    for library in libraries.into_values() {
        let apps = library.join("steamapps");
        let path = apps.join("common");
        if exists_dir(&path) {
            scanned.push(ScanRoot {
                path,
                launcher: Launcher::Steam,
            });
        }
        for entry in entries(&apps) {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if !name.starts_with("appmanifest_") || !name.ends_with(".acf") {
                continue;
            }
            let Some(vdf) = read_vdf(&entry.path()) else {
                continue;
            };
            let Some(app) = vdf.get("appstate") else {
                continue;
            };
            let Some(folder) = app
                .get("installdir")
                .and_then(Vdf::text)
                .and_then(clean_folder)
            else {
                continue;
            };
            let Some(id) = app
                .get("appid")
                .and_then(Vdf::text)
                .and_then(|value| value.parse::<u32>().ok())
            else {
                continue;
            };
            let title = app
                .get("name")
                .and_then(Vdf::text)
                .unwrap_or(folder)
                .to_owned();
            let root = apps.join("common").join(folder);
            let executables = executables(&root, &title);
            if let Some(game) = make_game(root, title, Launcher::Steam, Some(id), executables) {
                found(game);
            }
        }
    }
    scanned
}

fn epic(games: &mut Vec<Game>) {
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Manifest {
        install_location: PathBuf,
        display_name: String,
        launch_executable: PathBuf,
    }
    let Some(program_data) = env::var_os("ProgramData") else {
        return;
    };
    for file in entries(&PathBuf::from(program_data).join("Epic/EpicGamesLauncher/Data/Manifests"))
    {
        if !file.path().extension().is_some_and(|ext| ext == "item") {
            continue;
        }
        let Ok(raw) = platform::read_bounded(&file.path(), 8_000_000) else {
            continue;
        };
        let Ok(meta) = serde_json::from_slice::<Manifest>(&raw) else {
            continue;
        };
        let mut exe = executables(&meta.install_location, &meta.display_name);
        let primary = meta.install_location.join(meta.launch_executable);
        if primary
            .canonicalize()
            .ok()
            .zip(meta.install_location.canonicalize().ok())
            .is_some_and(|(file, root)| relative_child(&root, &file))
            && valid_exe(&primary)
        {
            exe.retain(|file| file != &primary);
            exe.insert(0, primary);
        }
        if let Some(game) = make_game(
            meta.install_location,
            meta.display_name,
            Launcher::Epic,
            None,
            exe,
        ) {
            games.push(game);
        }
    }
}

pub fn auto(mut report: impl FnMut(Vec<Game>)) -> (Vec<Game>, Vec<ScanRoot>) {
    let mut games = Vec::new();
    let settings = platform::powershell(r#"
        [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
        $steam = @((Get-ItemProperty 'HKCU:\Software\Valve\Steam' -ErrorAction SilentlyContinue).SteamPath, (Get-ItemProperty 'HKLM:\SOFTWARE\WOW6432Node\Valve\Steam' -ErrorAction SilentlyContinue).InstallPath) | Where-Object { $_ }
        $gog = Get-ItemProperty 'HKLM:\SOFTWARE\WOW6432Node\GOG.com\Games\*','HKLM:\SOFTWARE\GOG.com\Games\*' -ErrorAction SilentlyContinue | Where-Object { $_.path -and $_.gameName } | ForEach-Object { @{ root=$_.path; title=$_.gameName } }
        $drives = [IO.DriveInfo]::GetDrives() | Where-Object { $_.DriveType -eq 'Fixed' } | ForEach-Object { $_.Name }
        @{steam=@($steam); gog=@($gog); drives=@($drives)} | ConvertTo-Json -Depth 3 -Compress
    "#, &[]).ok().and_then(|output| serde_json::from_slice::<serde_json::Value>(&output.stdout).ok());
    let values = |key: &str| {
        settings
            .as_ref()
            .and_then(|root| root.get(key))
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
    };
    let mut steam_roots: Vec<_> = values("steam")
        .filter_map(|item| item.as_str().map(PathBuf::from))
        .collect();
    let drives: Vec<_> = values("drives").filter_map(|item| item.as_str()).collect();
    if let Some(program_files) = env::var_os("ProgramFiles(x86)") {
        steam_roots.push(PathBuf::from(program_files).join("Steam"));
    }
    for drive in &drives {
        let disk = Path::new(drive);
        steam_roots.extend([
            disk.join("SteamLibrary"),
            disk.join("Steam"),
            disk.join("Program Files (x86)/Steam"),
        ]);
    }
    let mut batch = Vec::new();
    let mut first = true;
    let mut roots = steam(&steam_roots, |game| {
        batch.push(game);
        if first || batch.len() >= 8 {
            report(std::mem::take(&mut batch));
            first = false;
        }
    });
    let mut discovered = Vec::new();
    epic(&mut discovered);
    roots.extend(discovered.iter().map(|g| ScanRoot {
        path: g.root.clone(),
        launcher: g.launcher,
    }));
    batch.extend(discovered);
    if !batch.is_empty() {
        report(batch);
    }

    for drive in drives {
        let disk = Path::new(drive);
        for (folder, launcher) in [
            ("XboxGames", Launcher::Xbox),
            ("GOG Games", Launcher::Gog),
            ("Games/GOG Games", Launcher::Gog),
            ("Battle.net Games", Launcher::BattleNet),
            ("Games/Battle.net", Launcher::BattleNet),
            ("Program Files/EA Games", Launcher::Ea),
            ("EA Games", Launcher::Ea),
            (
                "Program Files (x86)/Ubisoft/Ubisoft Game Launcher/games",
                Launcher::Ubisoft,
            ),
            ("Ubisoft Games", Launcher::Ubisoft),
            ("Program Files/Epic Games", Launcher::Epic),
            ("Epic Games", Launcher::Epic),
        ] {
            let path = disk.join(folder);
            if exists_dir(&path) {
                scan_children(&mut games, &path, launcher, launcher == Launcher::Xbox);
                roots.push(ScanRoot { path, launcher });
            }
        }
        for title in [
            "Diablo IV",
            "Diablo III",
            "World of Warcraft",
            "Overwatch",
            "StarCraft II",
            "Hearthstone",
            "Call of Duty",
        ] {
            for location in [
                disk.join(title),
                disk.join("Program Files (x86)").join(title),
            ] {
                let exe = executables(&location, title);
                if let Some(game) =
                    make_game(location, title.into(), Launcher::BattleNet, None, exe)
                {
                    roots.push(ScanRoot {
                        path: game.root.clone(),
                        launcher: game.launcher,
                    });
                    games.push(game);
                }
            }
        }
    }
    for game in values("gog") {
        let Some((title, root)) = game["title"].as_str().zip(game["root"].as_str()) else {
            continue;
        };
        let root = PathBuf::from(root);
        let exe = executables(&root, title);
        if let Some(game) = make_game(root, title.into(), Launcher::Gog, None, exe) {
            roots.push(ScanRoot {
                path: game.root.clone(),
                launcher: game.launcher,
            });
            games.push(game);
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    roots.retain(|entry| seen.insert(directory_key(&entry.path)));
    roots.sort_by_cached_key(|entry| path_key(&entry.path));
    (games, roots)
}

pub fn merge(games: &mut Vec<Game>, found: Vec<Game>) {
    let mut index: BTreeMap<_, _> = games
        .iter()
        .enumerate()
        .map(|(i, game)| (game.id(), i))
        .collect();
    for game in found {
        let id = game.id();
        if let Some(&i) = index.get(&id) {
            let old = &mut games[i];
            let has_named_protection = game.anti_cheat().is_some();
            if game.steam_id.is_some()
                || old.launcher == Launcher::Manual
                || game.launcher == Launcher::Epic
            {
                old.title = game.title;
                old.launcher = game.launcher;
                old.steam_id = game.steam_id.or(old.steam_id);
            }
            if game.risk == Risk::Online
                && (old.risk != Risk::Online || has_named_protection || old.anti_cheat().is_none())
            {
                old.risk = Risk::Online;
                old.risk_source = game.risk_source;
            }
            for exe in game.executables {
                if !old
                    .executables
                    .iter()
                    .any(|p| path_key(p) == path_key(&exe))
                {
                    old.executables.push(exe);
                }
            }
            old.executables.retain(|p| valid_exe(p));
        } else {
            index.insert(id, games.len());
            games.push(game);
        }
    }
    games.sort_by_cached_key(|game| game.title.to_lowercase());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam_discovers_a_game_in_a_secondary_library() {
        let folder = std::env::temp_dir().join(format!("ngx-steam-test-{}", std::process::id()));
        let steam = folder.join("Steam");
        let library = folder.join("SteamLibrary");
        let game = library.join("steamapps/common/Test Game");
        let executable = game.join("Binaries/Win64/TestGame-Win64-Shipping.exe");
        fs::create_dir_all(executable.parent().unwrap()).unwrap();
        fs::create_dir_all(steam.join("steamapps")).unwrap();
        fs::write(&executable, b"fixture").unwrap();
        let library_path = library.to_string_lossy().replace('\\', r"\\");
        fs::write(
            steam.join("steamapps/libraryfolders.vdf"),
            format!(r#""libraryfolders" {{ "1" {{ "path" "{library_path}" }} }}"#),
        )
        .unwrap();
        fs::write(
            library.join("steamapps/appmanifest_12345.acf"),
            r#""AppState" { "appid" "12345" "name" "Test Game" "installdir" "Test Game" }"#,
        )
        .unwrap();
        let mut results = Vec::new();
        let roots = super::steam(&[steam], |game| results.push(game));
        let common = library.join("steamapps/common");
        assert_eq!(roots.len(), 1);
        assert!(already_scanned(&common, &[], &roots));
        assert!(already_scanned(&common.join("."), &[], &roots));
        assert_eq!(
            title_anti_cheat("Overwatch 2", None),
            Some("Blizzard Defense Matrix")
        );
        assert_eq!(
            named_anti_cheat("Local marker: BEService_x64.exe"),
            Some("BattlEye")
        );
        let _ = fs::remove_dir_all(&folder);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].steam_id, Some(12345));
        assert_eq!(results[0].executables, [executable]);
    }
}
