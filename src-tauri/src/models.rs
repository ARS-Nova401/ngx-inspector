use serde::{Deserialize, Serialize};
use std::collections::HashMap;

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopInfo {
    pub version: String,
    pub is_portable: bool,
    pub data_dir: String,
    pub cache_dir: String,
    pub profiles_dir: String,
    pub backups_dir: String,
    pub tools_dir: String,
    pub has_nvidia_inspector_tool: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanFolderInput {
    pub id: String,
    pub launcher: String,
    pub path: String,
    pub enabled: bool,
    pub detected_titles: usize,
    #[serde(default)]
    pub exists_on_disk: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameDlss5Payload {
    pub enabled: bool,
    pub installed: bool,
    pub selected_dlss_sr_version: String,
    pub selected_dlss_fg_version: String,
    pub selected_dlss_neural_version: String,
    pub override_stack: String,
    pub upscaler_mode: String,
    pub neural_model_scale: u32,
    pub nexus222_fg_mode: String,
    pub nexus222_perf_profile: String,
    pub disable_in_game_msaa_confirmed: bool,
    pub multiplayer_override_unlocked: bool,
    pub installed_files: Vec<String>,
    pub original_state_backed_up: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restored_to_original_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install_status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detected_stack_label: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing_files: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changed_files: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mod_loaded_status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mod_loaded_detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub neural_verified_status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub neural_verified_detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DetectedDlssVersions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sr_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fg_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rr_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sr_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fg_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rr_path: Option<String>,
    #[serde(default)]
    pub has_swapped_backup: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScannedGameProfile {
    pub id: String,
    pub title: String,
    pub executable: String,
    pub launcher: String,
    pub install_path: String,
    pub api: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exe_architecture: Option<String>,
    pub has_native_dlss: bool,
    pub is_multiplayer: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anti_cheat_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steam_app_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_artwork_url: Option<String>,
    pub title_accent: String,
    pub genre: String,
    pub last_modified: String,
    pub driver_overrides: HashMap<String, String>,
    pub dlss5: GameDlss5Payload,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detected_dlss_versions: Option<DetectedDlssVersions>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanGamesResult {
    pub games: Vec<ScannedGameProfile>,
    pub folder_counts: HashMap<String, usize>,
    pub scanned_folder_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuAdapterSummary {
    pub index: u32,
    pub name: String,
    pub series_id: String,
    pub driver_version: String,
    pub vram_total_gb: f64,
    pub backend: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveGpuTelemetry {
    pub available: bool,
    #[serde(default)]
    pub gpu_index: u32,
    #[serde(default)]
    pub gpu_count: u32,
    pub gpu_name: String,
    pub series_id: String,
    pub driver_version: String,
    pub core_clock_mhz: f64,
    pub memory_clock_mhz: f64,
    pub temp_c: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hotspot_temp_c: Option<f64>,
    pub vram_used_gb: f64,
    pub vram_total_gb: f64,
    pub gpu_util_pct: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mem_util_pct: Option<f64>,
    pub power_w: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_limit_w: Option<f64>,
    pub fan_pct: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pstate: Option<String>,
    #[serde(default)]
    pub telemetry_backend: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GithubDlssReleaseItem {
    pub id: String,
    pub version: String,
    pub release_date: String,
    pub release_url: String,
    pub download_url: String,
    pub asset_name: String,
    pub size_mb: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadAssetResult {
    pub success: bool,
    pub tag: String,
    pub cached_path: String,
    pub file_count: usize,
    pub files: Vec<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyNipResult {
    pub success: bool,
    pub nip_path: String,
    pub applied_to_driver: bool,
    pub used_inspector_tool: bool,
    #[serde(default)]
    pub backend_used: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NipFileImportResult {
    pub file_name: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dlss5DiskInspection {
    /// "verified" | "external_detected" | "files_changed" | "incomplete" | "not_installed"
    pub install_status: String,
    pub installed: bool,
    /// "x64" | "x86"
    pub exe_architecture: String,
    /// "DX12" | "DX11" | "Vulkan" | "DX9_10"
    pub detected_api: String,
    pub proxy_dll_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consumer_dll_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detected_stack_label: Option<String>,
    pub present_files: Vec<String>,
    pub missing_files: Vec<String>,
    #[serde(default)]
    pub changed_files: Vec<String>,
    pub original_state_backed_up: bool,
    pub in_game_hotkeys: Vec<String>,
    #[serde(default)]
    pub mod_loaded_status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mod_loaded_detail: Option<String>,
    #[serde(default)]
    pub neural_verified_status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub neural_verified_detail: Option<String>,
    pub summary: String,
    #[serde(default)]
    pub detected_dlss_versions: DetectedDlssVersions,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dlss5InstallProgressEvent {
    pub game_id: String,
    pub step_index: usize,
    pub total_steps: usize,
    pub step_title: String,
    pub detail: String,
    /// "running" | "done" | "error"
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallDlss5Request {
    pub game_id: String,
    pub game_title: String,
    pub install_path: String,
    #[serde(default)]
    pub executable: String,
    #[serde(default)]
    pub api: String,
    pub override_stack: String,
    pub selected_dlss_sr_version: String,
    pub selected_dlss_neural_version: String,
    pub upscaler_mode: String,
    pub neural_model_scale: u32,
    pub nexus222_fg_mode: String,
    pub nexus222_perf_profile: String,
    #[serde(default = "default_true")]
    pub auto_download_missing: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dlss5OperationResult {
    pub success: bool,
    pub installed_files: Vec<String>,
    pub backed_up_files: Vec<String>,
    pub backup_dir: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inspection: Option<Dlss5DiskInspection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchGameRequest {
    #[serde(default)]
    pub game_id: Option<String>,
    pub title: String,
    pub install_path: String,
    pub executable: String,
    pub launcher: String,
    #[serde(default)]
    pub steam_app_id: Option<String>,
    #[serde(default)]
    pub prefer_direct_exe: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchGameResult {
    pub success: bool,
    pub method: String,
    pub target: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedDiskInventory {
    pub cached_dlss_versions: Vec<String>,
    pub cached_dependency_ids: Vec<String>,
    pub has_nvidia_inspector: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayMetrics {
    pub physical_width: u32,
    pub physical_height: u32,
    pub logical_width: u32,
    pub logical_height: u32,
    pub viewport_width: u32,
    pub viewport_height: u32,
    pub scale_factor: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monitor_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_rate_hz: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanBatchProgressEvent {
    pub drive_key: String,
    pub scanned_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game: Option<ScannedGameProfile>,
    pub total_found_so_far: usize,
    pub active_drives: Vec<String>,
    pub completed_tasks: usize,
    pub total_tasks: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppReleaseUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_name: String,
    pub published_at: String,
    pub release_url: String,
    pub download_url: String,
    pub asset_name: String,
    pub asset_size_mb: String,
    pub notes: String,
    pub is_portable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdateActionResult {
    pub success: bool,
    pub downloaded_path: String,
    pub launched_installer: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DlssSwapResult {
    pub success: bool,
    pub swapped_files: Vec<String>,
    pub message: String,
    pub versions: DetectedDlssVersions,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NgxIndicatorStatus {
    pub enabled: bool,
    pub raw_value: u32,
    pub registry_path: String,
    pub requires_admin: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupRestoreDiffItem {
    pub setting_id: String,
    pub setting_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup_value: Option<String>,
    pub change_kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupRestoreDiff {
    pub backup_path: String,
    pub profile_name: String,
    pub total_backup_settings: usize,
    pub total_current_settings: usize,
    pub changes: Vec<BackupRestoreDiffItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameSessionEndedEvent {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game_id: Option<String>,
    pub install_path: String,
    pub executable: String,
    pub mod_loaded_status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mod_loaded_detail: Option<String>,
    pub neural_verified_status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub neural_verified_detail: Option<String>,
}


