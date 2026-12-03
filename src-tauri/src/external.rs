//! Explicit intake of pinned third-party artifacts. No recursive game-folder traversal.
use super::*;
use std::collections::BTreeMap;
use std::io::Write;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub path: String,
    pub sha256: String,
    pub change: String,
    after: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub items: Vec<Item>,
    pub retained: Vec<String>,
    pub undo_available: bool,
    pub backup: Option<String>,
    pub legacy: bool,
}

#[derive(Serialize, Deserialize)]
struct Record {
    game: PathBuf,
    id: String,
    folder: String,
    items: Vec<Item>,
}

fn check(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let relative = Path::new(relative);
    if !relative
        .components()
        .all(|c| matches!(c, std::path::Component::Normal(_)))
        || relative.as_os_str().is_empty()
    {
        return Err("Invalid relative path.".into());
    }
    let path = root.join(relative);
    if path.ancestors().any(linked) {
        return Err(format!("Linked path: {}", path.display()));
    }
    Ok(path)
}

fn context(paths: &AppPaths, req: &InstallDlss5Request) -> Result<(PathBuf, PathBuf), String> {
    let game = Path::new(&req.install_path);
    if slugify(&req.game_id).is_empty()
        || !game.is_absolute()
        || game.ancestors().any(linked)
        || Path::new(&req.executable).components().count() != 1
        || !check(game, &req.executable)?.is_file()
    {
        return Err("Select the game executable in its original directory.".into());
    }
    if req.is_multiplayer
        || crate::scanner::detect_multiplayer_and_anticheat(
            &crate::scanner::find_game_root_from_exe(game),
            req.steam_app_id.as_deref(),
        )
        .0
    {
        return Err("Protected game: external mod changes are blocked.".into());
    }
    let record = check(
        &paths.data_dir,
        &format!("external-backups/{}.json", slugify(&req.game_id)),
    )?;
    Ok((game.canonicalize().map_err(err)?, record))
}

pub(super) fn operation_lock(paths: &AppPaths, game: &Path) -> Result<fs::File, String> {
    let root = paths.data_dir.join("operation-locks");
    if root.ancestors().any(linked) {
        return Err("Linked operation lock directory.".into());
    }
    fs::create_dir_all(&root).map_err(err)?;
    let id = digest(
        game.canonicalize()
            .map_err(err)?
            .to_string_lossy()
            .to_ascii_lowercase()
            .as_bytes(),
    );
    let p = check(&root, &id)?;
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(p)
        .map_err(err)?;
    lock.try_lock()
        .map_err(|_| "Another operation is using this game directory.".to_owned())?;
    Ok(lock)
}

#[cfg(windows)]
fn pin_directories(game: &Path, items: &[Item]) -> Result<Vec<fs::File>, String> {
    use std::os::windows::fs::OpenOptionsExt;
    let mut dirs = std::collections::BTreeSet::new();
    for i in items {
        for dir in check(game, &i.path)?.parent().unwrap().ancestors() {
            dirs.insert(dir.to_owned());
        }
    }
    dirs.into_iter()
        .map(|d| {
            let f = fs::OpenOptions::new()
                .access_mode(0x80)
                .share_mode(3)
                .custom_flags(0x02000000 | 0x00200000)
                .open(&d)
                .map_err(err)?;
            if linked(&d) {
                return Err("Directory became a reparse point.".into());
            }
            Ok(f)
        })
        .collect()
}
#[cfg(not(windows))]
fn pin_directories(_: &Path, _: &[Item]) -> Result<Vec<fs::File>, String> {
    Ok(Vec::new())
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn edited(path: &str, bytes: &[u8]) -> Option<Vec<u8>> {
    let src = std::str::from_utf8(bytes).ok()?;
    let mut section = "";
    let mut out = String::new();
    for raw in src.split_inclusive('\n') {
        let line = raw.trim_end_matches(['\n', '\r']);
        let trimmed = line.trim().trim_start_matches('\u{feff}');
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            section = &trimmed[1..trimmed.len() - 1];
        }
        if let Some((key, value)) = line.split_once('=') {
            if path.ends_with("OptiScaler.ini")
                && section.eq_ignore_ascii_case("DlssNr")
                && key.trim().eq_ignore_ascii_case("Enabled")
                && matches!(value.trim().to_ascii_lowercase().as_str(), "true" | "1")
            {
                out.push_str(key);
                out.push_str("=false");
                out.push_str(&raw[line.len()..]);
                continue;
            }
            if path == "ReShadePreset.ini" && section.is_empty() && key.trim() == "Techniques" {
                let entries: Vec<_> = value
                    .split(',')
                    .filter(|v| v.trim() != "DLSS5_Feed@DLSS5_Feed.fx")
                    .collect();
                out.push_str(key);
                out.push('=');
                out.push_str(&entries.join(","));
                out.push_str(&raw[line.len()..]);
                continue;
            }
        }
        out.push_str(raw);
    }
    (src != out).then(|| out.into_bytes())
}

fn digest(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn pinned_files() -> Vec<(&'static str, &'static str)> {
    let mut candidates = vec![
        ("renodx-dlss5.addon64", RENODX),
        ("renodx.addon64", RENODX),
        ("dlss5-feed.addon64", FEED64),
        ("dlss5-feed.addon32", FEED32),
        ("host64/dlss5-feed-host64.exe", FEED_HOST),
        ("reshade-shaders/Shaders/DLSS5_Feed.fx", FEED_SHADER),
        ("DLSS5_Feed.fx", FEED_SHADER),
    ];
    for p in [
        "dxgi.dll",
        "version.dll",
        "winmm.dll",
        "dbghelp.dll",
        "winhttp.dll",
        "wininet.dll",
        "OptiScaler.dll",
        "host64/winmm.dll",
    ] {
        candidates.push((p, OPTISCALER));
    }
    candidates
}

fn reno_name(name: &str) -> bool {
    matches!(name, "renodx-dlss5.addon64" | "renodx.addon64")
}
fn archived_reno(hash: &str) -> bool {
    static ARCHIVES: std::sync::OnceLock<BTreeMap<String, String>> = std::sync::OnceLock::new();
    ARCHIVES
        .get_or_init(|| {
            serde_json::from_str(include_str!("renodx-archives.json")).expect("release hashes")
        })
        .values()
        .any(|h| h == hash)
}
fn plausible_reno(game: &Path, path: &Path) -> bool {
    if !["dxgi.dll", "ReShade.ini", "nvngx_dlssnr.dll"]
        .iter()
        .all(|n| check(game, n).is_ok_and(|p| p.is_file()))
        || !path.metadata().is_ok_and(|m| m.len() <= 32 * 1024 * 1024)
    {
        return false;
    }
    let pe = inspect_pe_executable(path);
    if !pe.is_valid_pe || pe.architecture != "x64" {
        return false;
    }
    let Ok(bytes) = fs::read(path) else {
        return false;
    };
    let nt = bytes
        .get(0x3c..0x40)
        .and_then(|v| v.try_into().ok())
        .map(u32::from_le_bytes)
        .unwrap_or(0) as usize;
    if !bytes
        .get(nt + 22..nt + 24)
        .and_then(|v| v.try_into().ok())
        .map(u16::from_le_bytes)
        .is_some_and(|flags| flags & 0x2000 != 0)
    {
        return false;
    }
    [
        b"ReShadeRegisterAddon".as_slice(),
        b"renodx-dlss5",
        b"nvngx_dlssnr.dll",
    ]
    .iter()
    .all(|marker| {
        bytes
            .windows(marker.len())
            .any(|window| window.eq_ignore_ascii_case(marker))
    })
}

// A legacy inventory identifies an old layout; only independent file identities authorize quarantine.
fn legacy_layout(paths: &AppPaths, game: &Path, id: &str) -> bool {
    let backup = paths.backups_dir.join(slugify(id));
    let manifest = game.join(MANIFEST_FILE);
    if backup.ancestors().any(linked)
        || linked(&manifest)
        || fs::symlink_metadata(backup.join(RECEIPT)).is_ok()
        || !manifest
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() < 1024 * 1024)
    {
        return false;
    }
    fs::read(manifest)
        .ok()
        .and_then(|data| serde_json::from_slice::<StagedManifest>(&data).ok())
        .is_some_and(|m| {
            m.game_id == id
                && Path::new(&m.backup_dir).ends_with(Path::new("backups").join(slugify(id)))
                && m.exe_architecture == "x86"
                && m.override_stack == "dlss5_dx11_bridge"
                && ["dlss5-feed.addon32", "host64/dlss5-feed-host64.exe"]
                    .iter()
                    .all(|n| {
                        m.staged_relative_paths
                            .iter()
                            .any(|p| p.replace('\\', "/") == *n)
                    })
        })
}
fn inventory(game: &Path) -> Result<(Vec<Item>, Vec<String>), String> {
    let mut choices = BTreeMap::new();
    let mut keep = Vec::new();
    let mut feeder = false;
    let mut opti_dirs = HashSet::new();
    for (name, pin) in pinned_files() {
        let p = check(game, name)?;
        if !p.is_file() {
            continue;
        }
        let hash = digest_file(&p)?;
        if hash != pin && reno_name(name) {
            let known = archived_reno(&hash);
            if known || plausible_reno(game, &p) {
                choices.insert(name,Item{path:name.into(),sha256:hash,after:None,change:if known {
                    "Move archived RenoDX release to backup"
                }else{"Review candidate: unverified RenoDX build (ReShade registration and DLSS-NR markers); quarantine only"}.into()});
                continue;
            }
        }
        if hash != pin {
            let detail = if hash == RESHADE64 || hash == RESHADE32 {
                "shared ReShade loader"
            } else {
                "identity not matched"
            };
            keep.push(format!("{name} — {detail}"));
            continue;
        }
        if pin == FEED32 || pin == FEED64 {
            feeder = true;
        }
        if pin == OPTISCALER {
            opti_dirs.insert(if name.starts_with("host64/") {
                "host64/OptiScaler.ini"
            } else {
                "OptiScaler.ini"
            });
        }
        choices.insert(
            name,
            Item {
                path: name.into(),
                sha256: hash,
                change: "Move verified mod file to backup".into(),
                after: None,
            },
        );
    }
    if feeder {
        opti_dirs.insert("ReShadePreset.ini");
    }
    for name in opti_dirs {
        let p = check(game, name)?;
        if !p.is_file() || p.metadata().map_err(err)?.len() > 1024 * 1024 {
            continue;
        }
        let data = fs::read(p).map_err(err)?;
        if let Some(after) = edited(name, &data) {
            let change = if name.ends_with("OptiScaler.ini") {
                "Disable only [DlssNr] Enabled"
            } else {
                "Remove only DLSS5_Feed from active Techniques"
            };
            choices.insert(
                name,
                Item {
                    path: name.into(),
                    sha256: digest(&data),
                    change: change.into(),
                    after: Some(digest(&after)),
                },
            );
        }
    }
    for name in [
        "ReShade.ini",
        "nvngx_dlss.dll",
        "nvngx_dlssnr.dll",
        "host64/nvngx_dlss.dll",
        "host64/nvngx_dlssnr.dll",
        "reshade-shaders",
    ] {
        if check(game, name)?.exists() {
            keep.push(format!("{name} — retained"));
        }
    }
    Ok((choices.into_values().collect(), keep))
}

fn load(record: &Path, game: &Path, id: &str) -> Result<Record, String> {
    let r: Record = serde_json::from_slice(&fs::read(record).map_err(err)?).map_err(err)?;
    if r.game != game
        || r.id != id
        || !r.folder.starts_with(".ngx-external-")
        || Path::new(&r.folder).components().count() != 1
    {
        return Err("External recovery record belongs to another directory.".into());
    }
    let pins = pinned_files();
    let mut seen = HashSet::new();
    for item in &r.items {
        let settings = matches!(
            item.path.as_str(),
            "OptiScaler.ini" | "host64/OptiScaler.ini" | "ReShadePreset.ini"
        );
        let valid_hash = |v: &str| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit());
        let valid = if item.after.as_deref() == Some(RENODX) && reno_name(&item.path)
            || item.after.as_deref() == Some(FEED32) && item.path == "dlss5-feed.addon32"
        {
            valid_hash(&item.sha256)
        } else if settings {
            valid_hash(&item.sha256) && item.after.as_deref().is_some_and(valid_hash)
        } else {
            item.after.is_none()
                && (pins.contains(&(item.path.as_str(), item.sha256.as_str()))
                    || (reno_name(&item.path) && valid_hash(&item.sha256)))
        };
        if !valid || !seen.insert(&item.path) {
            return Err("Invalid external recovery inventory.".into());
        }
    }
    check(game, &r.folder)?;
    Ok(r)
}

pub fn preview(paths: &AppPaths, req: &InstallDlss5Request) -> Result<Preview, String> {
    let (game, record) = context(paths, req)?;
    let backup = if record.exists() {
        Some(
            game.join(load(&record, &game, &req.game_id)?.folder)
                .display()
                .to_string(),
        )
    } else {
        None
    };
    let legacy = legacy_layout(paths, &game, &req.game_id);
    let (items, retained) = if (!legacy && game.join(MANIFEST_FILE).exists()) || backup.is_some() {
        (Vec::new(), Vec::new())
    } else {
        inventory(&game)?
    };
    Ok(Preview {
        items,
        retained,
        legacy,
        undo_available: backup.is_some() && (legacy || !game.join(MANIFEST_FILE).exists()),
        backup,
    })
}

// Exclusive publication never replaces a file created after preflight.
fn publish(bytes: &[u8], target: &Path) -> Result<(), String> {
    let mut tmp = tempfile::NamedTempFile::new_in(target.parent().ok_or("Invalid destination")?)
        .map_err(err)?;
    tmp.write_all(bytes)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(err)?;
    tmp.persist_noclobber(target).map_err(err)?;
    Ok(())
}

fn undo(game: &Path, receipt: &Path, r: &Record) -> Result<(), String> {
    let backup = check(game, &r.folder)?;
    let mut todo = Vec::new();
    for item in &r.items {
        let saved = check(&backup, &item.path)?;
        if !saved.exists() {
            if digest_file(&check(game, &item.path)?)? != item.sha256 {
                return Err(format!("Missing recovery file: {}", item.path));
            }
            continue;
        }
        if digest_file(&saved)? != item.sha256 {
            return Err(format!("Backup changed: {}", item.path));
        }
        let target = check(game, &item.path)?;
        if target.exists()
            && !item
                .after
                .as_ref()
                .is_some_and(|expected| digest_file(&target).as_ref() == Ok(expected))
        {
            return Err(format!("Undo stopped before overwriting {}. Preserve the newer file outside the game directory first.",item.path));
        }
        todo.push((item, saved, target));
    }
    let staging = tempfile::tempdir_in(&backup).map_err(err)?;
    let mut restored = Vec::new();
    let mut displaced = Vec::new();
    let result = (|| -> Result<(), String> {
        for (index, (item, saved, target)) in todo.iter().enumerate() {
            if target.exists() {
                let previous = staging.path().join(index.to_string());
                fs::rename(target, &previous).map_err(err)?;
                displaced.push((previous.clone(), target));
                if !item
                    .after
                    .as_ref()
                    .is_some_and(|h| digest_file(&previous).as_ref() == Ok(h))
                {
                    return Err(format!("Target changed during undo: {}", item.path));
                }
            }
            fs::hard_link(saved, target).map_err(err)?;
            restored.push((item, target));
        }
        fs::remove_file(receipt).map_err(err)
    })();
    if let Err(failure) = result {
        let mut conflicts = Vec::new();
        for (index, (item, target)) in restored.into_iter().rev().enumerate() {
            let staged = staging.path().join(format!("restored-{index}"));
            if fs::rename(target, &staged).is_err() {
                conflicts.push(target.display().to_string());
            } else if digest_file(&staged).as_ref() != Ok(&item.sha256) {
                if fs::hard_link(&staged, target).is_err() {
                    conflicts.push(target.display().to_string());
                }
            } else if fs::remove_file(staged).is_err() {
                conflicts.push(target.display().to_string());
            }
        }
        for (previous, target) in displaced.into_iter().rev() {
            if fs::hard_link(previous, target).is_err() {
                conflicts.push(target.display().to_string());
            }
        }
        if !conflicts.is_empty() {
            return Err(format!(
                "{failure}. Conflicting files: {}. Preserved at {}",
                conflicts.join(", "),
                staging.keep().display()
            ));
        }
        return Err(format!(
            "Undo rolled back: {failure}. External backup retained."
        ));
    }
    drop(staging);
    for (_, saved, _) in todo {
        fs::remove_file(saved).map_err(err)?;
    }
    for item in &r.items {
        for p in Path::new(&item.path).ancestors().skip(1) {
            let _ = fs::remove_dir(backup.join(p));
        }
    }
    let _ = fs::remove_dir(backup);
    Ok(())
}

pub fn change(
    paths: &AppPaths,
    req: &InstallDlss5Request,
    action: &str,
    selected: &[Item],
) -> Result<String, String> {
    let _lock = INSTALL_LOCK.lock().map_err(err)?;
    let (game, receipt) = context(paths, req)?;
    let _process_lock = operation_lock(paths, &game)?;
    let legacy = legacy_layout(paths, &game, &req.game_id);
    if !(legacy && matches!(action, "undo" | "remove" | "addon"))
        && (game.join(MANIFEST_FILE).exists()
            || paths.backups_dir.join(slugify(&req.game_id)).exists())
    {
        return Err(
            "Finish managed restoration or review its records before changing external files."
                .into(),
        );
    }
    if action == "undo" {
        let r = load(&receipt, &game, &req.game_id)?;
        let _dirs = pin_directories(&game, &r.items)?;
        undo(&game, &receipt, &r)?;
        return Ok("External backup restored.".into());
    }
    if !matches!(action, "remove" | "replace" | "addon") || selected.is_empty() || receipt.exists()
    {
        return Err("Select verified files or undo the existing external backup first.".into());
    }
    let (live, _) = inventory(&game)?;
    let mut seen = HashSet::new();
    if !selected
        .iter()
        .all(|i| live.contains(i) && seen.insert(&i.path))
    {
        return Err("The selection changed. Refresh the preview.".into());
    }
    let mut items = selected.to_vec();
    let mut replacement = None;
    if action == "addon" {
        if items.len() != 1 {
            return Err("Select one add-on to replace.".into());
        }
        let item = &mut items[0];
        let pe = inspect_pe_executable(&check(&game, &req.executable)?);
        let api =
            infer_api_from_pe_and_dir(&pe, &game, &req.executable, req.steam_app_id.as_deref());
        let (pkg, repo, asset, hash) = if reno_name(&item.path)
            && pe.architecture == "x64"
            && api.as_deref() == Some("DX12")
            && [
                "dxgi.dll",
                "nvngx_dlss.dll",
                "nvngx_dlssnr.dll",
                "ReShade.ini",
            ]
            .iter()
            .all(|name| check(&game, name).is_ok_and(|p| p.is_file()))
        {
            ("renodx", "RankFTW/rhi-repo", "renodx-dlss5.addon64", RENODX)
        } else if legacy
            && item.path == "dlss5-feed.addon32"
            && pe.architecture == "x86"
            && api.as_deref() == Some("DX11")
            && verify_pinned(&check(&game, "host64/dlss5-feed-host64.exe")?, FEED_HOST).is_ok()
        {
            (
                "dlss5_feeder",
                "jlrouzies-fr/DLSS5-Feeder",
                "dlss5-feed.addon32",
                FEED32,
            )
        } else {
            return Err(
                "The existing add-on route or matching host could not be confirmed.".into(),
            );
        };
        ensure_package(paths, pkg, repo, &[(asset, hash)], true, || {})?;
        let bytes = fs::read(paths.deps_cache_dir.join(pkg).join(asset)).map_err(err)?;
        if digest(&bytes) != hash {
            return Err("Replacement package changed.".into());
        }
        item.after = Some(hash.into());
        replacement = Some(bytes);
    }
    let _dirs = pin_directories(&game, selected)?;
    let tmp = tempfile::Builder::new()
        .prefix(".ngx-external-")
        .tempdir_in(&game)
        .map_err(err)?;
    // Verify hard-link support before detaching any file (needed for non-overwriting undo).
    let probe = tmp.path().join("probe");
    fs::write(&probe, []).map_err(err)?;
    fs::hard_link(&probe, tmp.path().join("probe-link")).map_err(err)?;
    fs::remove_file(probe).map_err(err)?;
    fs::remove_file(tmp.path().join("probe-link")).map_err(err)?;
    let r = Record {
        game: game.clone(),
        id: req.game_id.clone(),
        folder: tmp.path().file_name().unwrap().to_string_lossy().into(),
        items,
    };
    fs::create_dir_all(receipt.parent().unwrap()).map_err(err)?;
    publish(&serde_json::to_vec(&r).map_err(err)?, &receipt)?;
    let backup = tmp.keep();
    let apply = (|| -> Result<(), String> {
        for item in &r.items {
            let src = check(&game, &item.path)?;
            let saved = check(&backup, &item.path)?;
            fs::create_dir_all(saved.parent().unwrap()).map_err(err)?;
            if digest_file(&src)? != item.sha256 {
                return Err("Selection changed during intake.".into());
            }
            fs::rename(&src, &saved).map_err(err)?;
            if digest_file(&saved)? != item.sha256 {
                return Err(format!("File changed during move: {}", item.path));
            }
            if let Some(bytes) = replacement.as_ref() {
                publish(bytes, &src)?;
            } else if let Some(hash) = &item.after {
                let data = edited(&item.path, &fs::read(&saved).map_err(err)?)
                    .ok_or("Settings changed")?;
                if digest(&data) != *hash {
                    return Err("Settings changed".into());
                }
                publish(&data, &src)?;
            }
        }
        if action == "replace" {
            let mut auto = req.clone();
            auto.override_stack = "auto".into();
            install_locked(paths, &auto, |_| {}, true)?;
        }
        Ok(())
    })();
    if let Err(failure) = apply {
        return match undo(&game, &receipt, &r) {
            Ok(()) => Err(format!("Operation rolled back: {failure}")),
            Err(e) => Err(format!(
                "{failure}. Recovery required: {e}. Backup: {}",
                backup.display()
            )),
        };
    }
    Ok(format!(
        "Selected external files backed up in {}. {}",
        backup.display(),
        if action == "replace" {
            "Managed files installed. Runtime unconfirmed."
        } else {
            "Other game files retained."
        }
    ))
}

pub(super) fn local_addon_config(path: &Path) -> bool {
    if !path.exists() {
        return true;
    }
    if path.ancestors().any(linked) || !path.metadata().is_ok_and(|m| m.len() <= 1024 * 1024) {
        return false;
    }
    let Ok(text) = fs::read_to_string(path) else {
        return false;
    };
    let mut section = "";
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') && line.ends_with(']') {
            section = &line[1..line.len() - 1];
            continue;
        }
        if section.eq_ignore_ascii_case("ADDON") {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            if k.trim().eq_ignore_ascii_case("AddonPath")
                && !matches!(v.trim(), "" | "." | ".\\" | "./")
            {
                return false;
            }
            if k.trim().eq_ignore_ascii_case("DisabledAddons") && !v.trim().is_empty() {
                return false;
            }
        }
    }
    true
}
