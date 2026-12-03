mod dlss5;
mod downloads;
mod inspector;
mod models;
mod nip_manager;
mod profile_sync;
mod scanner;
mod storage;
mod telemetry;
mod window;

use models::{
    AppReleaseUpdateInfo, AppUpdateActionResult, ApplyNipResult, CachedDiskInventory, DesktopInfo,
    DisplayMetrics, Dlss5DiskInspection, Dlss5OperationResult, DownloadAssetResult,
    GithubDlssReleaseItem, InstallDlss5Request, LaunchGameRequest, LaunchGameResult,
    LiveGpuTelemetry, NipFileImportResult, ScanFolderInput, ScanGamesResult, ScannedGameProfile,
};
use nip_manager::{BackupEntry, NipDiffResult};
use profile_sync::ProfileRegistryManifest;
use storage::AppPaths;
use tauri::{Emitter, Manager};

async fn run_blocking<T, F>(work: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| format!("Background task error: {e}"))
}

#[tauri::command]
async fn get_desktop_info() -> Result<DesktopInfo, String> {
    run_blocking(|| AppPaths::resolve().to_desktop_info()).await
}

#[tauri::command]
fn get_display_metrics(app: tauri::AppHandle) -> Result<DisplayMetrics, String> {
    if let Some(win) = app.get_webview_window("main") {
        Ok(window::read_window_display_metrics(&win))
    } else {
        Err("Main window is not available.".to_string())
    }
}

#[tauri::command]
async fn load_persisted_state() -> Result<Option<String>, String> {
    run_blocking(|| {
        let paths = AppPaths::resolve();
        storage::load_state_json(&paths)
    })
    .await
}

#[tauri::command]
async fn save_persisted_state(json: String) -> Result<(), String> {
    run_blocking(move || {
        let paths = AppPaths::resolve();
        storage::save_state_json(&paths, &json)
    })
    .await?
}

#[tauri::command]
async fn list_cached_items() -> Result<CachedDiskInventory, String> {
    run_blocking(|| AppPaths::resolve().inventory_cached_items()).await
}

#[tauri::command]
async fn open_path_in_explorer(target_path: String) -> Result<(), String> {
    run_blocking(move || storage::open_in_file_manager(&target_path)).await?
}

#[tauri::command]
async fn open_external_url(url: String) -> Result<(), String> {
    run_blocking(move || storage::open_external_url(&url)).await?
}

#[tauri::command]
async fn get_default_scan_folders() -> Result<Vec<ScanFolderInput>, String> {
    run_blocking(scanner::discover_default_scan_folders).await
}

#[tauri::command]
async fn pick_scan_folder() -> Result<Option<String>, String> {
    run_blocking(scanner::pick_folder_dialog).await
}

#[tauri::command]
async fn pick_game_executable(timestamp: String) -> Result<Option<ScannedGameProfile>, String> {
    run_blocking(move || scanner::pick_game_exe_dialog(&timestamp)).await
}

#[tauri::command]
async fn scan_games_on_disk(
    app: tauri::AppHandle,
    folders: Vec<ScanFolderInput>,
    timestamp: String,
) -> Result<ScanGamesResult, String> {
    run_blocking(move || {
        scanner::scan_all_games_streaming(&folders, &timestamp, |evt| {
            let _ = app.emit("game-scan-batch", evt);
        })
    })
    .await
}

#[tauri::command]
async fn poll_gpu_telemetry() -> Result<LiveGpuTelemetry, String> {
    run_blocking(telemetry::query_nvidia_smi).await
}

#[tauri::command]
async fn fetch_github_dlss_releases() -> Result<Vec<GithubDlssReleaseItem>, String> {
    run_blocking(downloads::fetch_nvidia_dlss_releases).await?
}

#[tauri::command]
async fn check_app_update() -> Result<AppReleaseUpdateInfo, String> {
    run_blocking(|| {
        let paths = AppPaths::resolve();
        downloads::check_ngx_inspector_release_update(&paths, env!("CARGO_PKG_VERSION"))
    })
    .await?
}

#[tauri::command]
async fn download_and_apply_app_update(
    download_url: String,
    asset_name: String,
) -> Result<AppUpdateActionResult, String> {
    run_blocking(move || {
        let paths = AppPaths::resolve();
        downloads::download_and_apply_app_update(&paths, &download_url, &asset_name)
    })
    .await?
}

#[tauri::command]
async fn download_dlss_version(
    version_id: String,
    version: String,
    download_url: String,
) -> Result<DownloadAssetResult, String> {
    run_blocking(move || {
        let paths = AppPaths::resolve();
        downloads::download_dlss_to_cache(&paths, &version_id, &version, &download_url)
    })
    .await?
}

#[tauri::command]
async fn sync_and_download_dependency(
    dep_id: String,
    github_repo: String,
) -> Result<DownloadAssetResult, String> {
    run_blocking(move || {
        let paths = AppPaths::resolve();
        let into_tools = dep_id.eq_ignore_ascii_case("nvidiaProfileInspector");
        downloads::sync_and_download_github_repo(&paths, &dep_id, &github_repo, into_tools)
    })
    .await?
}

#[tauri::command]
async fn apply_nip_profile(game_title: String, nip_xml: String) -> Result<ApplyNipResult, String> {
    run_blocking(move || {
        let paths = AppPaths::resolve();
        inspector::apply_nip_profile_to_driver(&paths, &game_title, &nip_xml)
    })
    .await?
}

#[tauri::command]
async fn export_nip_file(default_name: String, nip_xml: String) -> Result<Option<String>, String> {
    run_blocking(move || inspector::export_nip_with_dialog(&default_name, &nip_xml)).await?
}

#[tauri::command]
async fn import_nip_file() -> Result<Option<NipFileImportResult>, String> {
    run_blocking(inspector::import_nip_with_dialog).await?
}

#[tauri::command]
async fn preview_nip_diff(
    target_exe: String,
    incoming_nip_xml: String,
) -> Result<NipDiffResult, String> {
    run_blocking(move || {
        let paths = AppPaths::resolve();
        nip_manager::preview_nip_diff(&paths, &target_exe, &incoming_nip_xml)
    })
    .await?
}

#[tauri::command]
async fn apply_nip_with_backup(
    target_exe: String,
    incoming_nip_xml: String,
    selected_setting_ids: Option<Vec<u32>>,
) -> Result<String, String> {
    run_blocking(move || {
        let paths = AppPaths::resolve();
        nip_manager::apply_nip_with_backup(
            &paths,
            &target_exe,
            &incoming_nip_xml,
            selected_setting_ids,
        )
    })
    .await?
}

#[tauri::command]
async fn list_profile_backups() -> Result<Vec<BackupEntry>, String> {
    run_blocking(|| {
        let paths = AppPaths::resolve();
        nip_manager::list_profile_backups(&paths)
    })
    .await?
}

#[tauri::command]
async fn restore_profile_backup(backup_path: String) -> Result<(), String> {
    run_blocking(move || {
        let paths = AppPaths::resolve();
        nip_manager::restore_profile_backup(&paths, &backup_path)
    })
    .await?
}

#[tauri::command]
async fn fetch_profile_registry(url: String) -> Result<ProfileRegistryManifest, String> {
    run_blocking(move || profile_sync::fetch_profile_registry(&url)).await?
}

#[tauri::command]
async fn download_and_verify_nip(
    nip_url: String,
    expected_sha256: String,
) -> Result<String, String> {
    run_blocking(move || profile_sync::download_and_verify_nip(&nip_url, &expected_sha256)).await?
}

#[tauri::command]
async fn install_dlss5_to_game(
    app: tauri::AppHandle,
    req: InstallDlss5Request,
) -> Result<Dlss5OperationResult, String> {
    run_blocking(move || {
        let paths = AppPaths::resolve();
        dlss5::install_dlss5_to_game_dir_with_progress(&paths, &req, move |evt| {
            let _ = app.emit("dlss5-install-progress", evt);
        })
    })
    .await?
}

#[tauri::command]
async fn inspect_game_dlss5_status(
    game_id: String,
    install_path: String,
    executable: String,
) -> Result<Dlss5DiskInspection, String> {
    run_blocking(move || {
        let paths = AppPaths::resolve();
        dlss5::inspect_game_dlss5_on_disk(&paths, &game_id, &install_path, &executable)
    })
    .await
}

#[tauri::command]
async fn launch_game(req: LaunchGameRequest) -> Result<LaunchGameResult, String> {
    run_blocking(move || storage::launch_installed_game(&req)).await?
}

#[tauri::command]
async fn uninstall_dlss5_from_game(
    game_id: String,
    install_path: String,
) -> Result<Dlss5OperationResult, String> {
    run_blocking(move || {
        let paths = AppPaths::resolve();
        dlss5::uninstall_dlss5_from_game_dir(&paths, &game_id, &install_path)
    })
    .await?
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
                let win_for_events = win.clone();
                win.on_window_event(move |event| {
                    if matches!(
                        event,
                        tauri::WindowEvent::Resized(_)
                            | tauri::WindowEvent::Moved(_)
                            | tauri::WindowEvent::ScaleFactorChanged { .. }
                    ) {
                        let metrics = window::read_window_display_metrics(&win_for_events);
                        let _ = win_for_events.emit("display-metrics-changed", metrics);
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_desktop_info,
            get_display_metrics,
            load_persisted_state,
            save_persisted_state,
            list_cached_items,
            open_path_in_explorer,
            open_external_url,
            get_default_scan_folders,
            pick_scan_folder,
            pick_game_executable,
            scan_games_on_disk,
            poll_gpu_telemetry,
            fetch_github_dlss_releases,
            check_app_update,
            download_and_apply_app_update,
            download_dlss_version,
            sync_and_download_dependency,
            apply_nip_profile,
            export_nip_file,
            import_nip_file,
            preview_nip_diff,
            apply_nip_with_backup,
            list_profile_backups,
            restore_profile_backup,
            fetch_profile_registry,
            download_and_verify_nip,
            install_dlss5_to_game,
            inspect_game_dlss5_status,
            launch_game,
            uninstall_dlss5_from_game,
            apply_window_appearance,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ngx-inspector");
}
