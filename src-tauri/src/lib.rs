mod dlss5;
mod downloads;
mod inspector;
mod models;
mod scanner;
mod storage;
mod telemetry;
mod window;

use models::{
    ApplyNipResult, CachedDiskInventory, DesktopInfo, Dlss5OperationResult, DownloadAssetResult,
    GithubDlssReleaseItem, InstallDlss5Request, LiveGpuTelemetry, NipFileImportResult,
    ScanFolderInput, ScanGamesResult, ScannedGameProfile,
};
use storage::AppPaths;
use tauri::Manager;

#[tauri::command]
fn get_desktop_info() -> DesktopInfo {
    AppPaths::resolve().to_desktop_info()
}

#[tauri::command]
fn load_persisted_state() -> Option<String> {
    let paths = AppPaths::resolve();
    storage::load_state_json(&paths)
}

#[tauri::command]
fn save_persisted_state(json: String) -> Result<(), String> {
    let paths = AppPaths::resolve();
    storage::save_state_json(&paths, &json)
}

#[tauri::command]
fn list_cached_items() -> CachedDiskInventory {
    AppPaths::resolve().inventory_cached_items()
}

#[tauri::command]
fn open_path_in_explorer(target_path: String) -> Result<(), String> {
    storage::open_in_file_manager(&target_path)
}

#[tauri::command]
fn get_default_scan_folders() -> Vec<ScanFolderInput> {
    scanner::discover_default_scan_folders()
}

#[tauri::command]
fn pick_scan_folder() -> Option<String> {
    scanner::pick_folder_dialog()
}

#[tauri::command]
fn pick_game_executable(timestamp: String) -> Option<ScannedGameProfile> {
    scanner::pick_game_exe_dialog(&timestamp)
}

#[tauri::command]
fn scan_games_on_disk(folders: Vec<ScanFolderInput>, timestamp: String) -> ScanGamesResult {
    scanner::scan_all_games(&folders, &timestamp)
}

#[tauri::command]
fn poll_gpu_telemetry() -> LiveGpuTelemetry {
    telemetry::query_nvidia_smi()
}

#[tauri::command]
fn fetch_github_dlss_releases() -> Result<Vec<GithubDlssReleaseItem>, String> {
    downloads::fetch_nvidia_dlss_releases()
}

#[tauri::command]
fn download_dlss_version(
    version_id: String,
    version: String,
    download_url: String,
) -> Result<DownloadAssetResult, String> {
    let paths = AppPaths::resolve();
    downloads::download_dlss_to_cache(&paths, &version_id, &version, &download_url)
}

#[tauri::command]
fn sync_and_download_dependency(
    dep_id: String,
    github_repo: String,
) -> Result<DownloadAssetResult, String> {
    let paths = AppPaths::resolve();
    let into_tools = dep_id.eq_ignore_ascii_case("nvidiaProfileInspector");
    downloads::sync_and_download_github_repo(&paths, &dep_id, &github_repo, into_tools)
}

#[tauri::command]
fn apply_nip_profile(game_title: String, nip_xml: String) -> Result<ApplyNipResult, String> {
    let paths = AppPaths::resolve();
    inspector::apply_nip_profile_to_driver(&paths, &game_title, &nip_xml)
}

#[tauri::command]
fn export_nip_file(default_name: String, nip_xml: String) -> Result<Option<String>, String> {
    inspector::export_nip_with_dialog(&default_name, &nip_xml)
}

#[tauri::command]
fn import_nip_file() -> Result<Option<NipFileImportResult>, String> {
    inspector::import_nip_with_dialog()
}

#[tauri::command]
fn install_dlss5_to_game(req: InstallDlss5Request) -> Result<Dlss5OperationResult, String> {
    let paths = AppPaths::resolve();
    dlss5::install_dlss5_to_game_dir(&paths, &req)
}

#[tauri::command]
fn uninstall_dlss5_from_game(
    game_id: String,
    install_path: String,
) -> Result<Dlss5OperationResult, String> {
    let paths = AppPaths::resolve();
    dlss5::uninstall_dlss5_from_game_dir(&paths, &game_id, &install_path)
}

#[tauri::command]
fn apply_window_appearance(
    app: tauri::AppHandle,
    theme: String,
    aero_effect: String,
    dpi_scale_percent: u32,
) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        window::apply_native_window_appearance(&win, &theme, &aero_effect, dpi_scale_percent)?;
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = window::apply_native_window_appearance(&win, "dark", "mica", 100);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_desktop_info,
            load_persisted_state,
            save_persisted_state,
            list_cached_items,
            open_path_in_explorer,
            get_default_scan_folders,
            pick_scan_folder,
            pick_game_executable,
            scan_games_on_disk,
            poll_gpu_telemetry,
            fetch_github_dlss_releases,
            download_dlss_version,
            sync_and_download_dependency,
            apply_nip_profile,
            export_nip_file,
            import_nip_file,
            install_dlss5_to_game,
            uninstall_dlss5_from_game,
            apply_window_appearance,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ngx-inspector");
}
