use crate::{drs, gpu, layout, nip, online, platform, scan, stage, theme, update};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Library,
    Monitor,
    Settings,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GamePage {
    Inspector,
    Neural,
    Details,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Appearance,
    Downloads,
    Library,
    Overlays,
    Source,
    Updates,
}
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum View {
    #[default]
    Grid,
    List,
    Detailed,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub light: bool,
    pub dark_variant: u8,
    pub accent: [u8; 3],
    pub aero: bool,
    pub dpi: u16,
    pub advanced: bool,
    pub view: View,
    pub gpu_preset: bool,
    pub series: gpu::Series,
    pub gpu_overlay: bool,
    pub dlss_overlay: bool,
    pub weekly: bool,
    pub scan_at_launch: bool,
    pub onboarded: bool,
    pub check_app_updates: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            light: false,
            dark_variant: 0,
            accent: [140, 216, 11],
            aero: true,
            dpi: 0,
            advanced: false,
            view: View::Grid,
            gpu_preset: true,
            series: gpu::Series::Auto,
            gpu_overlay: false,
            dlss_overlay: true,
            weekly: true,
            scan_at_launch: true,
            onboarded: false,
            check_app_updates: true,
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Stored {
    prefs: Preferences,
    games: Vec<scan::Game>,
    scan_folders: Vec<PathBuf>,
    auto_folders: Vec<scan::ScanRoot>,
}

pub enum Event {
    Games(Vec<scan::Game>, Option<PathBuf>),
    ScanProgress(Vec<scan::Game>),
    ScanFinished(usize, Vec<scan::ScanRoot>),
    Update(update::Status),
    InstallProgress(String, String),
    Art(String, Result<egui::ColorImage, String>),
    CustomArt(String, PathBuf, egui::ColorImage),
    Stage(String, stage::Status),
    DllTarget(String, online::Component, PathBuf),
    Driver(PathBuf, drs::Snapshot, bool),
    Risk(String, scan::Risk, String),
    Gpu(Vec<gpu::Sample>),
    Releases(online::Releases),
    Dependency(online::Dependency, online::Asset),
    PickedPayload(PathBuf, stage::Method, stage::Payload),
    Installation(
        String,
        PathBuf,
        crate::inspect::Installation,
        Option<String>,
    ),
    Imported(Vec<nip::Profile>),
    Message(String),
    Cancelled,
}

pub type JobResult = Result<Event, String>;

#[derive(Default)]
pub struct Confirmation {
    pub terms: bool,
    pub closed: bool,
    pub phrase: String,
}

impl Confirmation {
    pub fn ready(&self, online: bool) -> bool {
        self.terms && self.closed && self.phrase.trim() == Self::required(online)
    }

    pub fn required(online: bool) -> &'static str {
        if online {
            "ALLOW ONLINE OVERRIDE"
        } else {
            "ALLOW FILE CHANGES"
        }
    }
}

pub enum FileOperation {
    Neural {
        automatic: bool,
    },
    Sdk {
        destination: PathBuf,
        tag: String,
        kind: online::Component,
    },
}

pub struct App {
    pub prefs: Preferences,
    pub data: PathBuf,
    pub installed: bool,
    pub games: Vec<scan::Game>,
    pub folders: Vec<PathBuf>,
    pub auto_folders: Vec<scan::ScanRoot>,
    pub page: Page,
    pub section: Section,
    pub game_page: GamePage,
    pub selected: Option<String>,
    pub exe: Option<PathBuf>,
    pub filter: String,
    pub launcher: Option<scan::Launcher>,
    pub api: Option<scan::Api>,
    pub overrides_only: bool,
    pub driver: Option<drs::Snapshot>,
    pub changes: BTreeMap<u32, Option<drs::Value>>,
    pub driver_search: String,
    pub modified_only: bool,
    pub custom_id: String,
    pub custom_value: String,
    pub driver_confirm: bool,
    pub stage_status: Option<stage::Status>,
    pub installations: BTreeMap<String, crate::inspect::Installation>,
    pub directory_dialog: bool,
    pub directory_path: String,
    pub directory_error: Option<String>,
    pub monitor_mode: usize,
    pub monitor_paused: bool,
    pub download_filter: Option<online::Component>,
    pub statuses: BTreeMap<String, bool>,
    pub driver_overrides: BTreeMap<String, bool>,
    pub method: stage::Method,
    pub method_automatic: bool,
    pub payload: Option<stage::Payload>,
    pub confirm: Confirmation,
    pub pending_operation: Option<FileOperation>,
    pub install_progress: Option<(String, String)>,
    pub app_update: Option<Result<update::Status, String>>,
    pub transition_at: Instant,
    pub logo: egui::TextureHandle,
    pub releases: online::Releases,
    pub tag: String,
    pub component: online::Component,
    pub sdk_target: Option<(String, online::Component, PathBuf)>,
    pub dependency: online::Dependency,
    pub dependency_asset: Option<(online::Dependency, online::Asset)>,
    pub gpu_index: usize,
    pub gpus: Vec<gpu::Sample>,
    pub gpu_error: Option<String>,
    pub history: BTreeMap<String, VecDeque<gpu::Sample>>,
    pub art: BTreeMap<String, Option<egui::TextureHandle>>,
    pub imports: Vec<nip::Profile>,
    pub import_index: usize,
    pub show_import: bool,
    pub notice: Option<(String, bool)>,
    pub onboarding: u8,
    pub source_index: usize,
    pub backdrop_available: bool,
    context: egui::Context,
    busy: BTreeSet<&'static str>,
    sender: Sender<(&'static str, JobResult)>,
    receiver: Receiver<(&'static str, JobResult)>,
    gpu_at: Option<Instant>,
    release_at: Option<Instant>,
    last_prefs: Option<Preferences>,
    save_enabled: bool,
    pub dirty: bool,
}

impl App {
    pub fn new(ctx: &egui::Context) -> Self {
        theme::fonts(ctx);
        let own = std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(Path::to_owned))
            .unwrap_or_else(|| PathBuf::from("."));
        let args: Vec<_> = std::env::args_os().skip(1).collect();
        let installed = !args.iter().any(|arg| arg == "--portable")
            && (args.iter().any(|arg| arg == "--installed") || own.join(".installed").is_file());
        let data = if installed {
            std::env::var_os("LOCALAPPDATA").map_or_else(
                || own.join("portable_data"),
                |root| PathBuf::from(root).join("ngx-inspector"),
            )
        } else {
            own.join("portable_data")
        };
        let (stored, notice) =
            match platform::read_bounded(&data.join("library-v2.json"), 20_000_000) {
                Ok(raw) => match serde_json::from_slice::<Stored>(&raw) {
                    Ok(stored) => (stored, None),
                    Err(error) => (
                        Stored::default(),
                        Some((format!("Could not read the library: {error}"), true)),
                    ),
                },
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    (migrate(&data), None)
                }
                Err(error) => (Stored::default(), Some((error.to_string(), true))),
            };
        let releases = platform::read_bounded(&online::release_cache(&data), 3_000_000)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<online::Releases>(&bytes).ok())
            .unwrap_or_default();
        let tag = releases
            .entries
            .first()
            .map_or_else(String::new, |entry| entry.tag.clone());
        let (sender, receiver) = mpsc::channel();
        let logo =
            decode_art(include_bytes!("../assets/mark.png")).expect("Embedded app logo is valid");
        let logo = ctx.load_texture("ngx-inspector-mark", logo, egui::TextureOptions::LINEAR);
        let save_enabled = notice.is_none();
        let mut app = Self {
            prefs: stored.prefs,
            data,
            installed,
            games: stored.games,
            folders: stored.scan_folders,
            auto_folders: stored.auto_folders,
            page: Page::Library,
            section: Section::Downloads,
            game_page: GamePage::Inspector,
            selected: None,
            exe: None,
            filter: String::new(),
            launcher: None,
            api: None,
            overrides_only: false,
            driver: None,
            changes: BTreeMap::new(),
            driver_search: String::new(),
            modified_only: false,
            custom_id: String::new(),
            custom_value: String::new(),
            driver_confirm: false,
            stage_status: None,
            installations: BTreeMap::new(),
            directory_dialog: false,
            directory_path: String::new(),
            directory_error: None,
            monitor_mode: 0,
            monitor_paused: false,
            download_filter: None,
            statuses: BTreeMap::new(),
            driver_overrides: BTreeMap::new(),
            method: stage::Method::default(),
            method_automatic: true,
            payload: None,
            confirm: Confirmation::default(),
            pending_operation: None,
            install_progress: None,
            app_update: None,
            transition_at: Instant::now(),
            logo,
            releases,
            tag,
            component: online::Component::Sr,
            sdk_target: None,
            dependency: online::Dependency::Feeder,
            dependency_asset: None,
            gpu_index: 0,
            gpus: Vec::new(),
            gpu_error: None,
            history: BTreeMap::new(),
            art: BTreeMap::new(),
            imports: Vec::new(),
            import_index: 0,
            show_import: false,
            notice,
            onboarding: 0,
            source_index: 0,
            backdrop_available: false,
            context: ctx.clone(),
            busy: BTreeSet::new(),
            sender,
            receiver,
            last_prefs: None,
            save_enabled,
            dirty: false,
            gpu_at: None,
            release_at: None,
        };
        if !app.prefs.onboarded {
            app.onboarding = 1;
        }
        if app.prefs.check_app_updates {
            app.check_updates();
        }
        if app.prefs.onboarded && app.prefs.scan_at_launch {
            app.scan_auto();
        }
        app
    }

    pub fn palette(&self) -> theme::Palette {
        theme::Palette::new(self.prefs.light, self.prefs.dark_variant, self.prefs.accent)
    }

    pub fn uses_aero(&self) -> bool {
        self.prefs.aero && (self.prefs.light || self.prefs.dark_variant == 0)
    }

    pub fn busy(&self, job: &'static str) -> bool {
        self.busy.contains(job)
    }

    pub fn job(
        &mut self,
        job: &'static str,
        f: impl FnOnce() -> JobResult + Send + 'static,
    ) -> bool {
        if !self.busy.insert(job) {
            return false;
        }
        let sender = self.sender.clone();
        let ctx = self.context.clone();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))
                .unwrap_or_else(|_| Err("A background operation stopped unexpectedly.".into()));
            let _ = sender.send((job, result));
            ctx.request_repaint();
        });
        true
    }

    pub fn message(&mut self, message: impl Into<String>, error: bool) {
        self.notice = Some((message.into(), error));
    }

    pub fn game(&self) -> Option<&scan::Game> {
        let id = self.selected.as_ref()?;
        self.games.iter().find(|game| game.id() == *id)
    }

    pub fn game_mut(&mut self) -> Option<&mut scan::Game> {
        let id = self.selected.as_ref()?;
        self.games.iter_mut().find(|game| game.id() == *id)
    }

    pub fn installation(&self) -> Option<&crate::inspect::Installation> {
        self.exe
            .as_ref()
            .and_then(|exe| self.installations.get(&scan::path_key(exe)))
    }

    pub fn detected_for(&self, game: &scan::Game) -> Option<&crate::inspect::Installation> {
        self.installations
            .get(&scan::path_key(game.executables.first()?))
    }

    pub fn effective_api(&self, game: &scan::Game) -> scan::Api {
        if game.api != scan::Api::Unknown {
            return game.api;
        }
        let inspection = if self.selected.as_ref() == Some(&game.id()) {
            self.installation()
        } else {
            self.detected_for(game)
        };
        inspection.map_or(scan::Api::Unknown, |info| info.api)
    }

    pub fn check_updates(&mut self) {
        self.job("app_update", || Ok(Event::Update(update::check()?)));
    }

    pub fn request_file_operation(&mut self, operation: FileOperation) {
        let Some(game) = self.game() else { return };
        if game.risk == scan::Risk::SinglePlayer && game.anti_cheat().is_none() {
            self.run_file_operation(operation, stage::Authorization::Standard);
        } else {
            self.confirm = Confirmation::default();
            self.pending_operation = Some(operation);
        }
    }

    pub fn approve_file_operation(&mut self) {
        let online = self
            .game()
            .is_some_and(|game| game.risk == scan::Risk::Online || game.anti_cheat().is_some());
        if !self.confirm.ready(online) {
            return;
        }
        if let Some(operation) = self.pending_operation.take() {
            self.run_file_operation(operation, stage::Authorization::RiskAcknowledged);
        }
        self.confirm = Confirmation::default();
    }

    fn run_file_operation(&mut self, operation: FileOperation, approval: stage::Authorization) {
        let Some((mut game, exe)) = self.game().cloned().zip(self.exe.clone()) else {
            return;
        };
        game.api = self.effective_api(&game);
        let id = game.id();
        let data = self.data.clone();
        match operation {
            FileOperation::Neural { automatic } => {
                if self.busy("install") {
                    return;
                }
                let sender = self.sender.clone();
                let ctx = self.context.clone();
                let rtx50 = self.rtx50();
                let method = self.method;
                let local = (!automatic).then(|| self.payload.take()).flatten();
                self.install_progress = Some((id.clone(), "Preparing DLSS 5".into()));
                self.job("install", move || {
                    let progress = |label: &str| {
                        let _ = sender.send((
                            "install",
                            Ok(Event::InstallProgress(id.clone(), label.into())),
                        ));
                        ctx.request_repaint();
                    };
                    let status = if automatic {
                        stage::validate(&game, &exe, approval)?;
                        let payload =
                            crate::payload::download(&data, &game, &exe, method, progress)?;
                        stage::install(&data, &game, &exe, method, payload, rtx50, approval)?
                    } else {
                        stage::install(
                            &data,
                            &game,
                            &exe,
                            method,
                            local.ok_or("Choose a local package first.")?,
                            rtx50,
                            approval,
                        )?
                    };
                    Ok(Event::Stage(id, status))
                });
            }
            FileOperation::Sdk {
                destination,
                tag,
                kind,
            } => {
                self.job("swap", move || {
                    if online::cached(&data, &tag, kind).is_none() {
                        online::download(&data, &tag, kind)?;
                    }
                    Ok(Event::Stage(
                        id,
                        stage::swap(&data, &game, &exe, &destination, &tag, kind, approval)?,
                    ))
                });
            }
        }
    }

    pub fn navigate(&mut self, page: Page) {
        self.page = page;
        self.selected = None;
        self.exe = None;
        self.changes.clear();
        self.payload = None;
        self.confirm = Confirmation::default();
        self.pending_operation = None;
        self.transition_at = Instant::now();
    }

    pub fn open(&mut self, id: String, tab: GamePage) {
        self.page = Page::Library;
        self.selected = Some(id.clone());
        self.game_page = tab;
        self.transition_at = Instant::now();
        let Some(game) = self.game() else {
            return;
        };
        let exe = game.executables.first().cloned();
        let steam = game.steam_id;
        self.method = stage::Method::suggested(game.api);
        if let Some(exe) = exe {
            self.select_exe(exe);
        }
        if let Some(id_num) = steam {
            self.job("risk", move || {
                let (risk, source) = online::steam_risk(id_num)?;
                Ok(Event::Risk(id, risk, source))
            });
        }
    }

    pub fn select_exe(&mut self, exe: PathBuf) {
        self.exe = Some(exe);
        self.method_automatic = true;
        self.driver = None;
        self.stage_status = None;
        self.changes.clear();
        self.payload = None;
        self.confirm = Confirmation::default();
        self.pending_operation = None;
        self.driver_confirm = false;
        self.load_driver();
        self.inspect_files();
    }

    pub fn load_driver(&mut self) {
        let Some(exe) = self.exe.clone() else {
            return;
        };
        let ids: BTreeSet<_> = drs::COMMON
            .iter()
            .copied()
            .chain(self.changes.keys().copied())
            .collect();
        self.job("driver", move || {
            let ids = ids.into_iter().collect::<Vec<_>>();
            let snapshot = drs::read(&exe, &ids)?;
            Ok(Event::Driver(exe, snapshot, false))
        });
    }

    pub fn write_driver(&mut self) {
        let (Some(exe), Some(snapshot)) = (self.exe.clone(), self.driver.clone()) else {
            return;
        };
        let changes = self.changes.clone();
        self.job("driver", move || {
            let saved = drs::apply(&exe, &snapshot, &changes)?;
            Ok(Event::Driver(exe, saved, true))
        });
    }

    pub fn read_setting(&mut self, id: u32, value: drs::Value) {
        if let Some(snapshot) = &self.driver {
            if snapshot.settings.contains_key(&id) || drs::COMMON.contains(&id) {
                self.changes.insert(id, Some(value));
                return;
            }
        }
        let Some(exe) = self.exe.clone() else {
            return;
        };
        let ids = drs::COMMON
            .iter()
            .copied()
            .chain(self.changes.keys().copied())
            .chain([id])
            .collect::<Vec<_>>();
        if self.job("driver", move || {
            Ok(Event::Driver(exe.clone(), drs::read(&exe, &ids)?, false))
        }) {
            self.changes.insert(id, Some(value));
        }
    }

    pub fn inspect_files(&mut self) {
        self.probe_installation();
        let Some(game) = self.game() else {
            return;
        };
        let id = game.id();
        let root = game.root.clone();
        let data = self.data.clone();
        self.job("files", move || {
            let status = stage::inspect(&data, &root)?;
            Ok(Event::Stage(id, status))
        });
    }

    fn probe_installation(&mut self) {
        let Some((game, exe)) = self.game().cloned().zip(self.exe.clone()) else {
            return;
        };
        self.job("installation", move || {
            let result = crate::inspect::game(&game, &exe);
            let risk = if game.risk == scan::Risk::Online && game.anti_cheat().is_some() {
                None
            } else {
                scan::local_risk(&game.root)
            };
            Ok(Event::Installation(game.id(), exe, result, risk))
        });
    }

    pub fn scan_auto(&mut self) {
        let folders = self.folders.clone();
        let sender = self.sender.clone();
        let context = self.context.clone();
        self.job("scan", move || {
            let mut count = 0;
            let mut emit = |games: Vec<scan::Game>| {
                if games.is_empty() {
                    return;
                }
                count += games.len();
                let _ = sender.send(("scan", Ok(Event::ScanProgress(games))));
                context.request_repaint();
            };
            let (games, roots) = scan::auto(&mut emit);
            emit(games);
            for path in folders {
                emit(scan::manual_dir(path));
            }
            Ok(Event::ScanFinished(count, roots))
        });
    }

    pub fn scan_dir(&mut self) {
        self.directory_error = None;
        self.directory_dialog = true;
    }

    pub fn browse_dir(&mut self) {
        let custom = self.folders.clone();
        let automatic = self.auto_folders.clone();
        self.directory_error = None;
        self.job("scan", move || {
            let Some(folder) = platform::pick(platform::Picker::Folder)? else {
                return Ok(Event::Cancelled);
            };
            if scan::already_scanned(&folder, &custom, &automatic) {
                return Err("That folder is already in your scan list.".into());
            }
            Ok(Event::Games(scan::manual_dir(folder.clone()), Some(folder)))
        });
    }

    pub fn scan_typed_path(&mut self) {
        let path = PathBuf::from(self.directory_path.trim().trim_matches('"'));
        if !path.is_absolute() || !path.is_dir() {
            self.directory_error = Some("Enter an existing absolute folder path.".into());
            return;
        }
        let custom = self.folders.clone();
        let automatic = self.auto_folders.clone();
        self.directory_error = None;
        self.job("scan", move || {
            if scan::already_scanned(&path, &custom, &automatic) {
                return Err("That folder is already in your scan list.".into());
            }
            Ok(Event::Games(scan::manual_dir(path.clone()), Some(path)))
        });
    }

    pub fn add_exe(&mut self) {
        self.job("scan", || {
            let Some(exe) = platform::pick(platform::Picker::Exe)? else {
                return Ok(Event::Cancelled);
            };
            Ok(Event::Games(vec![scan::manual_exe(exe)?], None))
        });
    }

    pub fn set_art(&mut self, game: &scan::Game) {
        let key = game.id();
        let root = self.data.clone();
        self.job("custom_art", move || {
            let Some(src) = platform::pick(platform::Picker::Artwork)? else {
                return Ok(Event::Cancelled);
            };
            let bytes =
                platform::read_bounded(&src, 15_000_000).map_err(|error| error.to_string())?;
            let art = decode_art(&bytes)?;
            let target = root
                .join("artwork")
                .join(format!("{}.art", platform::sha256(key.as_bytes())?));
            platform::atomic_write(&target, &bytes).map_err(|error| error.to_string())?;
            Ok(Event::CustomArt(key, target, art))
        });
    }

    pub fn artwork(&mut self, game: &scan::Game) -> Option<egui::TextureHandle> {
        let id = game.id();
        if let Some(texture) = self.art.get(&id) {
            return texture.clone();
        }
        if game.steam_id.is_none() && game.art.is_none() {
            return None;
        }
        let root = self.data.clone();
        let game = game.clone();
        self.job("art", move || {
            let result = (|| {
                if let Some(path) = game.art {
                    if let Ok(bytes) = platform::read_bounded(&path, 15_000_000) {
                        if let Ok(art) = decode_art(&bytes) {
                            return Ok(art);
                        }
                    }
                }
                let app = game.steam_id.ok_or("No Steam App ID available.")?;
                let local = root.join("cache/artwork").join(format!("{app}.jpg"));
                if let Ok(bytes) = platform::read_bounded(&local, 8_000_000) {
                    if let Ok(art) = decode_art(&bytes) {
                        return Ok(art);
                    }
                }
                let bytes = online::artwork(app)?;
                let art = decode_art(&bytes)?;
                let _ = platform::atomic_write(&local, &bytes);
                Ok(art)
            })();
            Ok(Event::Art(id, result))
        });
        None
    }

    pub fn refresh(&mut self) {
        let data = self.data.clone();
        if self.job("releases", move || {
            Ok(Event::Releases(online::refresh(&data)?))
        }) {
            self.release_at = Some(Instant::now());
        }
    }

    pub fn gpu(&self) -> Option<&gpu::Sample> {
        self.gpus.get(self.gpu_index)
    }

    pub fn rtx50(&self) -> bool {
        self.gpu().and_then(|gpu| gpu::Series::detect(&gpu.name)) == Some(gpu::Series::Rtx50)
    }

    fn drain(&mut self) {
        while let Ok((job, message)) = self.receiver.try_recv() {
            if !matches!(
                &message,
                Ok(Event::ScanProgress(_) | Event::InstallProgress(_, _))
            ) {
                self.busy.remove(job);
                if job == "install" {
                    self.install_progress = None;
                }
            }
            match message {
                Ok(Event::Cancelled) => {}
                Ok(Event::Message(message)) => self.message(message, false),
                Ok(Event::ScanProgress(games)) => {
                    scan::merge(&mut self.games, games);
                    self.dirty = true;
                }
                Ok(Event::ScanFinished(count, roots)) => {
                    self.auto_folders = roots;
                    self.dirty = true;
                    self.message(
                        format!(
                            "Scan found {count} installation entries. {} in the library.",
                            self.games.len()
                        ),
                        false,
                    );
                }
                Ok(Event::Update(update)) => self.app_update = Some(Ok(update)),
                Ok(Event::InstallProgress(id, progress)) => {
                    self.install_progress = Some((id, progress))
                }
                Ok(Event::Games(games, folder)) => {
                    let count = games.len();
                    if let Some(folder) = folder {
                        self.directory_dialog = false;
                        if !self.folders.contains(&folder) {
                            self.folders.push(folder);
                            self.directory_path.clear();
                            self.directory_error = None;
                        }
                    }
                    scan::merge(&mut self.games, games);
                    self.dirty = true;
                    self.message(
                        format!(
                            "Scan found {count} installation entries. {} in the library.",
                            self.games.len()
                        ),
                        false,
                    );
                }
                Ok(Event::CustomArt(id, path, image)) => {
                    if let Some(game) = self.games.iter_mut().find(|game| game.id() == id) {
                        game.art = Some(path);
                    }
                    let texture =
                        self.context
                            .load_texture(&id, image, egui::TextureOptions::LINEAR);
                    self.art.insert(id, Some(texture));
                    self.dirty = true;
                }
                Ok(Event::Art(id, image)) => {
                    let texture = image.ok().map(|image| {
                        self.context
                            .load_texture(&id, image, egui::TextureOptions::LINEAR)
                    });
                    self.art.insert(id, texture);
                }
                Ok(Event::Gpu(samples)) => {
                    self.gpu_error = None;
                    for sample in &samples {
                        let queue = self.history.entry(sample.id.clone()).or_default();
                        queue.push_back(sample.clone());
                        if queue.len() > 90 {
                            queue.pop_front();
                        }
                    }
                    self.gpus = samples;
                    self.gpu_index = self.gpu_index.min(self.gpus.len().saturating_sub(1));
                }
                Ok(Event::Driver(exe, snapshot, applied)) => {
                    let id = scan::path_key(&exe);
                    let active = drs::NGX_SETTINGS.iter().any(|id| {
                        snapshot.settings.get(id).is_some_and(|entry| {
                            entry.local
                                && matches!(entry.value, drs::Value::Dword(value) if value != 0)
                        })
                    });
                    self.driver_overrides.insert(id, active);
                    if self.exe.as_ref() == Some(&exe) {
                        self.driver = Some(snapshot);
                        if applied {
                            self.changes.clear();
                            self.driver_confirm = false;
                            self.message("Driver changes saved and read back.", false);
                        }
                    } else if self.exe.is_some() && self.driver.is_none() {
                        self.load_driver();
                    }
                }
                Ok(Event::Stage(id, status)) => {
                    self.statuses.insert(
                        id.clone(),
                        !status.altered
                            && (status.mod_method.is_some() || !status.components.is_empty()),
                    );
                    if self.selected.as_ref() == Some(&id) {
                        self.stage_status = Some(status);
                        if job != "files" {
                            self.confirm = Confirmation::default();
                            self.probe_installation();
                        }
                    } else if self.exe.is_some() && self.stage_status.is_none() {
                        self.inspect_files();
                    }
                }
                Ok(Event::Installation(id, exe, result, risk)) => {
                    if self.selected.as_ref() == Some(&id) && self.exe.as_ref() == Some(&exe) {
                        if let Some(method) =
                            self.game().and_then(|game| result.recommend(game.api))
                        {
                            if self.method_automatic && self.payload.is_none() {
                                self.method = method;
                            }
                        }
                        if let Some(risk) = risk {
                            if let Some(game) = self.game_mut() {
                                game.risk = scan::Risk::Online;
                                game.risk_source = risk;
                                self.dirty = true;
                            }
                        }
                    }
                    self.installations.insert(scan::path_key(&exe), result);
                    if self.exe.as_ref().is_some_and(|selected| selected != &exe) {
                        self.probe_installation();
                    }
                }
                Ok(Event::DllTarget(id, component, path)) => {
                    self.sdk_target = Some((id, component, path));
                }
                Ok(Event::Risk(id, risk, source)) => {
                    if let Some(game) = self.games.iter_mut().find(|game| game.id() == id) {
                        if game.risk != scan::Risk::Online {
                            game.risk = risk;
                            game.risk_source = source;
                            self.dirty = true;
                        }
                    }
                }
                Ok(Event::Releases(releases)) => {
                    if self.tag.is_empty() {
                        self.tag = releases
                            .entries
                            .first()
                            .map_or_else(String::new, |item| item.tag.clone());
                    }
                    self.releases = releases;
                    self.message("NVIDIA DLSS release list updated.", false);
                }
                Ok(Event::Dependency(package, asset)) => {
                    self.dependency_asset = Some((package, asset))
                }
                Ok(Event::PickedPayload(exe, method, payload)) => {
                    if self.exe.as_ref() == Some(&exe) && self.method == method {
                        self.payload = Some(payload);
                    }
                }
                Ok(Event::Imported(profiles)) => {
                    self.import_index = self
                        .exe
                        .as_ref()
                        .and_then(|exe| exe.file_name())
                        .map(|name| name.to_string_lossy())
                        .and_then(|image| {
                            profiles.iter().position(|profile| {
                                profile
                                    .executables
                                    .iter()
                                    .any(|exe| exe.eq_ignore_ascii_case(&image))
                            })
                        })
                        .unwrap_or(0);
                    self.imports = profiles;
                    self.show_import = true;
                }
                Err(error) => match job {
                    "gpu" => {
                        self.gpu_error = Some(error);
                        self.gpus.clear();
                    }
                    "risk" => {}
                    "app_update" => self.app_update = Some(Err(error)),
                    "scan" if self.directory_dialog => self.directory_error = Some(error),
                    "releases" if self.page != Page::Settings => {}
                    "restore" | "swap" | "install" => {
                        self.message(error, true);
                        self.inspect_files();
                    }
                    _ => self.message(error, true),
                },
            }
        }
    }

    fn save(&mut self) {
        let stored = serde_json::json!({ "prefs": self.prefs, "games": self.games, "scan_folders": self.folders, "auto_folders": self.auto_folders });
        if let Err(error) = platform::atomic_write(
            &self.data.join("library-v2.json"),
            stored.to_string().as_bytes(),
        ) {
            self.message(format!("Could not save your library: {error}"), true);
        }
        self.dirty = false;
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        let p = self.palette().background;
        if self.backdrop_available && self.uses_aero() {
            [0.0, 0.0, 0.0, 0.0]
        } else {
            egui::Rgba::from(p).to_array()
        }
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.drain();
        let changed = self.last_prefs.as_ref() != Some(&self.prefs);
        if changed {
            theme::apply(ctx, self.palette(), self.prefs.light);
            self.backdrop_available = theme::native(frame, self.prefs.light, self.uses_aero());
            self.last_prefs = Some(self.prefs.clone());
            self.dirty = true;
        }
        let native = ctx.native_pixels_per_point().unwrap_or(1.0);
        let zoom = if self.prefs.dpi == 0 {
            1.0
        } else {
            f32::from(self.prefs.dpi) / (100.0 * native)
        };
        if (ctx.zoom_factor() - zoom).abs() > 0.01 {
            ctx.set_zoom_factor(zoom);
        }
        let interval = Duration::from_secs(2);
        let telem = !self.monitor_paused && (self.page == Page::Monitor || self.prefs.gpu_overlay);
        if self
            .gpu_at
            .is_none_or(|last| telem && last.elapsed() >= interval)
            && self.job("gpu", || Ok(Event::Gpu(gpu::sample()?)))
        {
            self.gpu_at = Some(Instant::now());
        }
        if telem {
            ctx.request_repaint_after(interval);
        }
        if self.prefs.weekly
            && self.releases.due()
            && self
                .release_at
                .is_none_or(|last| last.elapsed() >= Duration::from_secs(3600))
        {
            self.refresh();
        }
        ctx.request_repaint_after(Duration::from_secs(3600));
        layout::render(ctx, self);
        if self.last_prefs.as_ref() != Some(&self.prefs) {
            ctx.request_repaint();
        }
        if self.dirty && self.save_enabled {
            self.save();
        }
    }
}

fn decode_art(bytes: &[u8]) -> Result<egui::ColorImage, String> {
    use std::io::Cursor;
    let mut image = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| error.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(96_000_000);
    image.limits(limits);
    let resized = image
        .decode()
        .map_err(|error| error.to_string())?
        .thumbnail(720, 440)
        .to_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [resized.width() as usize, resized.height() as usize],
        resized.as_raw(),
    ))
}

fn migrate(data: &Path) -> Stored {
    let Some(legacy) = platform::read_bounded(&data.join("ngx_state.json"), 10_000_000)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
    else {
        return Stored::default();
    };
    let prefs = Preferences {
        light: legacy["theme"].as_str() == Some("Light"),
        advanced: legacy["view_mode"].as_str() == Some("Advanced"),
        view: match legacy["library_layout"].as_str() {
            Some("List") => View::List,
            Some("Detailed") => View::Detailed,
            _ => View::Grid,
        },
        dpi: match legacy["dpi_scale"].as_str() {
            Some("Percent100") => 100,
            Some("Percent125") => 125,
            Some("Percent150") => 150,
            Some("Percent175") => 175,
            Some("Percent200") => 200,
            _ => 0,
        },
        onboarded: legacy["onboarding_completed"].as_bool().unwrap_or(false),
        dlss_overlay: legacy["show_dlss_overlay"].as_bool().unwrap_or(true),
        weekly: legacy["weekly_dlss_check"].as_bool().unwrap_or(true),
        gpu_preset: legacy["gpu_preset_optional"].as_bool().unwrap_or(true),
        ..Preferences::default()
    };
    let scan_folders = legacy["scan_folders"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| item["enabled"].as_bool().unwrap_or(false))
        .filter_map(|item| item["path"].as_str().map(PathBuf::from))
        .filter(|folder| folder.is_dir())
        .collect();
    let mut games = Vec::new();
    for item in legacy["games"].as_array().into_iter().flatten() {
        let (Some(title), Some(exe), Some(folder)) = (
            item["title"].as_str(),
            item["executable"].as_str(),
            item["install_path"].as_str(),
        ) else {
            continue;
        };
        let exe = Path::new(folder).join(exe);
        if let Ok(mut game) = scan::manual_exe(exe) {
            game.title = title.into();
            if item["is_multiplayer"].as_bool() == Some(true) {
                game.risk = scan::Risk::Online;
                game.risk_source = "Previous library classification".into();
            }
            games.push(game);
        }
    }
    Stored {
        prefs,
        games,
        scan_folders,
        auto_folders: Vec::new(),
    }
}
