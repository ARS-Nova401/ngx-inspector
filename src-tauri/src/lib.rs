mod dlss5;
mod downloads;
mod inspector;
mod models;
mod nip_manager;
mod nvapi;
mod profile_sync;
mod scanner;
mod storage;
mod telemetry;
mod window;

use models::{
    AppReleaseUpdateInfo, AppUpdateActionResult, ApplyNipResult, BackupRestoreDiff,
    CachedDiskInventory, DesktopInfo, DetectedDlssVersions, DisplayMetrics, Dlss5DiskInspection,
    Dlss5OperationResult, DlssSwapResult, DownloadAssetResult, GithubDlssReleaseItem,
    GpuAdapterSummary, InstallDlss5Request, LaunchGameRequest, LaunchGameResult, LiveGpuTelemetry,
    NgxIndicatorStatus, NipFileImportResult, ScanFolderInput, ScanGamesResult, ScannedGameProfile,
};
use nip_manager::{BackupEntry, NipDiffResult};
use profile_sync::ProfileRegistryManifest;
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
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
async fn list_gpus() -> Result<Vec<GpuAdapterSummary>, String> {
    run_blocking(telemetry::list_gpus).await
}

#[tauri::command]
async fn poll_gpu_telemetry(gpu_index: Option<u32>) -> Result<LiveGpuTelemetry, String> {
    run_blocking(move || telemetry::query_telemetry(gpu_index)).await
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
    app: tauri::AppHandle,
    download_url: String,
    asset_name: String,
) -> Result<AppUpdateActionResult, String> {
    let result = run_blocking(move || {
        let paths = AppPaths::resolve();
        downloads::download_and_apply_app_update(&paths, &download_url, &asset_name)
    })
    .await??;

    if result.launched_installer {
        let app_handle = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(400));
            app_handle.exit(0);
        });
    }

    Ok(result)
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
async fn delete_cached_dlss_version(version_slug: String) -> Result<(), String> {
    run_blocking(move || {
        let paths = AppPaths::resolve();
        downloads::delete_cached_dlss_version(&paths, &version_slug)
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
async fn delete_cached_dependency(dep_id: String) -> Result<(), String> {
    run_blocking(move || {
        let paths = AppPaths::resolve();
        downloads::delete_cached_dependency(&paths, &dep_id)
    })
    .await?
}

#[tauri::command]
async fn get_ngx_dlss_indicator() -> Result<NgxIndicatorStatus, String> {
    run_blocking(inspector::get_ngx_dlss_indicator).await?
}

#[tauri::command]
async fn set_ngx_dlss_indicator(enabled: bool) -> Result<NgxIndicatorStatus, String> {
    run_blocking(move || inspector::set_ngx_dlss_indicator(enabled)).await?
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
async fn preview_backup_restore_diff(backup_path: String) -> Result<BackupRestoreDiff, String> {
    run_blocking(move || {
        let paths = AppPaths::resolve();
        nip_manager::preview_backup_restore_diff(&paths, &backup_path)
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
async fn delete_profile_backup(backup_path: String) -> Result<(), String> {
    run_blocking(move || {
        let paths = AppPaths::resolve();
        nip_manager::delete_profile_backup(&paths, &backup_path)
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
async fn inspect_game_dlss_versions(
    game_id: String,
    install_path: String,
) -> Result<DetectedDlssVersions, String> {
    run_blocking(move || {
        let paths = AppPaths::resolve();
        dlss5::inspect_game_dlss_versions(&paths, &game_id, &install_path)
    })
    .await?
}

#[tauri::command]
async fn swap_game_dlss_dlls(
    game_id: String,
    install_path: String,
    executable: String,
    sr_version: Option<String>,
    fg_version: Option<String>,
    rr_version: Option<String>,
) -> Result<DlssSwapResult, String> {
    run_blocking(move || {
        let paths = AppPaths::resolve();
        dlss5::swap_game_dlss_dlls(
            &paths,
            &game_id,
            &install_path,
            &executable,
            sr_version.as_deref(),
            fg_version.as_deref(),
            rr_version.as_deref(),
        )
    })
    .await?
}

#[tauri::command]
async fn restore_game_dlss_dlls(
    game_id: String,
    install_path: String,
    executable: String,
) -> Result<DlssSwapResult, String> {
    run_blocking(move || {
        let paths = AppPaths::resolve();
        dlss5::restore_game_dlss_dlls(&paths, &game_id, &install_path, &executable)
    })
    .await?
}

#[tauri::command]
async fn launch_game(
    app: tauri::AppHandle,
    req: LaunchGameRequest,
) -> Result<LaunchGameResult, String> {
    run_blocking(move || storage::launch_installed_game(&req, Some(&app))).await?
}

#[tauri::command]
async fn uninstall_dlss5_from_game(
    game_id: String,
    install_path: String,
    executable: Option<String>,
) -> Result<Dlss5OperationResult, String> {
    run_blocking(move || {
        let paths = AppPaths::resolve();
        dlss5::uninstall_dlss5_from_game_dir(
            &paths,
            &game_id,
            &install_path,
            executable.as_deref().unwrap_or(""),
        )
    })
    .await?
}

#[tauri::command]
async fn save_custom_artwork(game_id: String, bytes: Vec<u8>) -> Result<String, String> {
    run_blocking(move || {
        let paths = AppPaths::resolve();
        storage::save_custom_artwork(&paths, &game_id, &bytes)
    })
    .await?
}

#[tauri::command]
async fn remove_custom_artwork(game_id: String) -> Result<(), String> {
    run_blocking(move || {
        let paths = AppPaths::resolve();
        storage::remove_custom_artwork(&paths, &game_id);
    })
    .await
}

#[tauri::command]
async fn toggle_detached_perf_hud(app: tauri::AppHandle) -> Result<bool, String> {
    if let Some(existing) = app.get_webview_window("perf-hud") {
        let _ = existing.close();
        return Ok(false);
    }

    tauri::WebviewWindowBuilder::new(
        &app,
        "perf-hud",
        tauri::WebviewUrl::App("index.html?window=hud".into()),
    )
    .title("NGX Inspector HUD")
    .inner_size(300.0, 110.0)
    .resizable(false)
    .decorations(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .transparent(false)
    .build()
    .map_err(|e| format!("Failed creating detached performance HUD window: {e}"))?;

    Ok(true)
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

fn serve_artwork_protocol(uri_path: &str) -> tauri::http::Response<Vec<u8>> {
    let make_err = |status: u16, msg: &str| {
        tauri::http::Response::builder()
            .status(status)
            .header("Content-Type", "text/plain")
            .body(msg.as_bytes().to_vec())
            .unwrap_or_else(|_| tauri::http::Response::new(Vec::new()))
    };

    let clean_name = uri_path.trim_start_matches('/').split('?').next().unwrap_or("");
    let file_name = clean_name.rsplit('/').next().unwrap_or(clean_name);
    if file_name.is_empty()
        || file_name == "."
        || file_name == ".."
        || file_name.contains(['/', '\\'])
        || file_name.contains("..")
    {
        return make_err(400, "Invalid artwork path");
    }

    let paths = AppPaths::resolve();
    let target = paths.artwork_dir.join(file_name);
    let Ok(canon_root) = paths.artwork_dir.canonicalize() else {
        return make_err(404, "Artwork directory unavailable");
    };
    let Ok(canon_target) = target.canonicalize() else {
        return make_err(404, "Artwork not found");
    };
    if !canon_target.starts_with(&canon_root) || !canon_target.is_file() {
        return make_err(403, "Forbidden artwork path");
    }

    let Ok(bytes) = fs::read(&canon_target) else {
        return make_err(404, "Artwork unreadable");
    };

    let lower = file_name.to_ascii_lowercase();
    let mime = if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) || lower.ends_with(".png") {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
    {
        "image/jpeg"
    } else if bytes.len() >= 12
        && &bytes[0..4] == b"RIFF"
        && &bytes[8..12] == b"WEBP"
        || lower.ends_with(".webp")
    {
        "image/webp"
    } else {
        "application/octet-stream"
    };

    tauri::http::Response::builder()
        .status(200)
        .header("Content-Type", mime)
        .header("Cache-Control", "no-cache")
        .body(bytes)
        .unwrap_or_else(|_| tauri::http::Response::new(Vec::new()))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .register_uri_scheme_protocol("ngx-artwork", |_ctx, req| {
            serve_artwork_protocol(req.uri().path())
        })
        .setup(|app| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = window::apply_native_window_appearance(&win, "dark", "mica", 100);
                let win_for_events = win.clone();
                let last_emit_ms = AtomicU64::new(0);
                win.on_window_event(move |event| {
                    if matches!(
                        event,
                        tauri::WindowEvent::Resized(_)
                            | tauri::WindowEvent::Moved(_)
                            | tauri::WindowEvent::ScaleFactorChanged { .. }
                    ) {
                        let now_ms = SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_millis() as u64;
                        let prev = last_emit_ms.load(Ordering::Relaxed);
                        if now_ms.saturating_sub(prev) >= 120
                            && last_emit_ms
                                .compare_exchange(prev, now_ms, Ordering::SeqCst, Ordering::Relaxed)
                                .is_ok()
                        {
                            let metrics = window::read_window_display_metrics(&win_for_events);
                            let _ = win_for_events.emit("display-metrics-changed", metrics);
                        }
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
            list_gpus,
            poll_gpu_telemetry,
            fetch_github_dlss_releases,
            check_app_update,
            download_and_apply_app_update,
            download_dlss_version,
            delete_cached_dlss_version,
            sync_and_download_dependency,
            delete_cached_dependency,
            get_ngx_dlss_indicator,
            set_ngx_dlss_indicator,
            apply_nip_profile,
            export_nip_file,
            import_nip_file,
            preview_nip_diff,
            apply_nip_with_backup,
            list_profile_backups,
            preview_backup_restore_diff,
            restore_profile_backup,
            delete_profile_backup,
            fetch_profile_registry,
            download_and_verify_nip,
            install_dlss5_to_game,
            inspect_game_dlss5_status,
            inspect_game_dlss_versions,
            swap_game_dlss_dlls,
            restore_game_dlss_dlls,
            launch_game,
            uninstall_dlss5_from_game,
            save_custom_artwork,
            remove_custom_artwork,
            toggle_detached_perf_hud,
            apply_window_appearance,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ngx-inspector");
}
