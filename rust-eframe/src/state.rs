use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DarkVariant {
    Obsidian,
    AeroSlate,
    WarmGraphite,
}

impl DarkVariant {
    pub fn label(self) -> &'static str {
        match self {
            Self::Obsidian => "OLED Obsidian",
            Self::AeroSlate => "Aero Slate",
            Self::WarmGraphite => "Warm Graphite",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode {
    Basic,
    Advanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MainNav {
    Library,
    Monitor,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LibraryLayout {
    Grid,
    List,
    Detailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameTab {
    NvidiaInspector,
    Dlss5NeuralRendering,
    ProfileExportAndPaths,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SettingsCategory {
    DlssDownloads,
    HardwareAndMode,
    DpiAndTheme,
    GameScanner,
    BuildAndRelease,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DistributionMode {
    Portable,
    Installer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RtxSeries {
    Rtx30,
    Rtx40,
    Rtx50,
}

impl RtxSeries {
    pub fn label(self) -> &'static str {
        match self {
            Self::Rtx30 => "NVIDIA GeForce RTX 30 Series (Ampere)",
            Self::Rtx40 => "NVIDIA GeForce RTX 40 Series (Ada Lovelace)",
            Self::Rtx50 => "NVIDIA GeForce RTX 50 Series (Blackwell)",
        }
    }

    pub fn recommended_scale(self) -> u8 {
        match self {
            Self::Rtx30 => 67,
            Self::Rtx40 => 85,
            Self::Rtx50 => 100,
        }
    }

    pub fn recommended_upscaler(self) -> &'static str {
        match self {
            Self::Rtx30 => "DLSS Performance",
            Self::Rtx40 => "DLSS Balanced",
            Self::Rtx50 => "DLSS Quality",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DpiScale {
    Auto,
    Percent100,
    Percent125,
    Percent150,
    Percent175,
    Percent200,
}

impl DpiScale {
    pub fn resolve_pixels_per_point(self, native_os_ppp: Option<f32>, monitor_width: f32) -> f32 {
        match self {
            Self::Auto => {
                if let Some(os_ppp) = native_os_ppp {
                    os_ppp.clamp(1.0, 2.0)
                } else if monitor_width >= 3840.0 {
                    1.5
                } else if monitor_width >= 2560.0 {
                    1.25
                } else {
                    1.0
                }
            }
            Self::Percent100 => 1.0,
            Self::Percent125 => 1.25,
            Self::Percent150 => 1.5,
            Self::Percent175 => 1.75,
            Self::Percent200 => 2.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto (Windows OS & Resolution)",
            Self::Percent100 => "100% (1.00 ppp)",
            Self::Percent125 => "125% (1.25 ppp)",
            Self::Percent150 => "150% (1.50 ppp)",
            Self::Percent175 => "175% (1.75 ppp)",
            Self::Percent200 => "200% (2.00 ppp)",
        }
    }

    pub const ALL: [Self; 6] = [
        Self::Auto,
        Self::Percent100,
        Self::Percent125,
        Self::Percent150,
        Self::Percent175,
        Self::Percent200,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dlss5ModStack {
    RenoDxReshadeAddon,
    OptiScalerNativeDx12,
    Dlss5FeederLumenite,
    OptiScalerDx12Bridge,
    Dlss5Dx11Bridge,
    GitcLumeniteTraa,
    DxvkDlss5Feeder,
}

impl Dlss5ModStack {
    pub const ALL: [Self; 7] = [
        Self::RenoDxReshadeAddon,
        Self::OptiScalerNativeDx12,
        Self::Dlss5FeederLumenite,
        Self::OptiScalerDx12Bridge,
        Self::Dlss5Dx11Bridge,
        Self::GitcLumeniteTraa,
        Self::DxvkDlss5Feeder,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::RenoDxReshadeAddon => "RenoDX (via ReShade Add-on) [DX12 Native]",
            Self::OptiScalerNativeDx12 => "OptiScaler (Native DX12 Hook) [DX12]",
            Self::Dlss5FeederLumenite => "DLSS5-Feeder + LumeniteFX [DX12 / Vulkan]",
            Self::OptiScalerDx12Bridge => "OptiScaler (DX12 Bridge) [DX11 / Vulkan]",
            Self::Dlss5Dx11Bridge => "dlss5-dx11-bridge [DX11]",
            Self::GitcLumeniteTraa => "GITC + Lumenite TRAA [Legacy DX9/10]",
            Self::DxvkDlss5Feeder => "DXVK + DLSS5-Feeder [Legacy DX9/10]",
        }
    }
}

pub struct DrsOption {
    pub value: &'static str,
    pub label: &'static str,
    pub hex_dword: &'static str,
}

pub struct DrsParamSpec {
    pub id: &'static str,
    pub hex_id: &'static str,
    pub category: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub basic_visible: bool,
    pub default_value: &'static str,
    pub options: &'static [DrsOption],
}

pub static DRS_CATALOG: &[DrsParamSpec] = &[
    DrsParamSpec {
        id: "nvidia_smooth_motion",
        hex_id: "0x10E41F82",
        category: "Sync & Refresh",
        name: "NVIDIA Smooth Motion",
        description: "Driver-level AI optical-flow frame interpolation for DX11, DX12, and Vulkan titles.",
        basic_visible: true,
        default_value: "off",
        options: &[
            DrsOption { value: "off", label: "Off (Driver Default)", hex_dword: "0x00000000" },
            DrsOption { value: "on", label: "On (Enable Smooth Motion — DX11/DX12/Vulkan)", hex_dword: "0x00000001" },
        ],
    },
    DrsParamSpec {
        id: "smooth_motion_low_latency",
        hex_id: "0x10E41F83",
        category: "Sync & Refresh",
        name: "Smooth Motion - Low Latency Pacing",
        description: "Forces single-frame flip queue and VRR cadence alignment when Smooth Motion is active.",
        basic_visible: false,
        default_value: "auto",
        options: &[
            DrsOption { value: "auto", label: "Auto (Pair with Reflex / ULL)", hex_dword: "0x00000000" },
            DrsOption { value: "boost", label: "Force Reflex Boost + Tight Flip Queue", hex_dword: "0x00000001" },
        ],
    },
    DrsParamSpec {
        id: "vsync_control",
        hex_id: "0x00A879CF",
        category: "Sync & Refresh",
        name: "Vertical Sync (V-Sync)",
        description: "Synchronizes frame delivery with monitor refresh rate (Force On recommended with G-SYNC + Reflex).",
        basic_visible: true,
        default_value: "app_controlled",
        options: &[
            DrsOption { value: "app_controlled", label: "Use the 3D application setting", hex_dword: "0x60925292" },
            DrsOption { value: "force_off", label: "Force Off", hex_dword: "0x08416747" },
            DrsOption { value: "force_on", label: "Force On", hex_dword: "0x47814940" },
            DrsOption { value: "fast_sync", label: "Fast Sync", hex_dword: "0x18888888" },
        ],
    },
    DrsParamSpec {
        id: "gsync_mode",
        hex_id: "0x1094F157",
        category: "Sync & Refresh",
        name: "G-SYNC - Application Mode",
        description: "Controls Fullscreen and Windowed Variable Refresh Rate engagement.",
        basic_visible: true,
        default_value: "fullscreen_and_windowed",
        options: &[
            DrsOption { value: "off", label: "Off", hex_dword: "0x00000000" },
            DrsOption { value: "fullscreen_only", label: "Fullscreen Only", hex_dword: "0x00000001" },
            DrsOption { value: "fullscreen_and_windowed", label: "Fullscreen and Windowed", hex_dword: "0x00000002" },
        ],
    },
    DrsParamSpec {
        id: "max_frame_rate",
        hex_id: "0x10835002",
        category: "Sync & Refresh",
        name: "Frame Rate Limiter V3",
        description: "Driver-level FPS cap for VRR range stability and power efficiency.",
        basic_visible: true,
        default_value: "off",
        options: &[
            DrsOption { value: "off", label: "Off (Unlimited)", hex_dword: "0x00000000" },
            DrsOption { value: "60", label: "60 FPS", hex_dword: "0x0000003C" },
            DrsOption { value: "116", label: "116 FPS (120Hz VRR)", hex_dword: "0x00000074" },
            DrsOption { value: "138", label: "138 FPS (144Hz VRR)", hex_dword: "0x0000008A" },
            DrsOption { value: "225", label: "225 FPS (240Hz VRR)", hex_dword: "0x000000E1" },
        ],
    },
    DrsParamSpec {
        id: "low_latency_mode",
        hex_id: "0x0005F543",
        category: "Sync & Refresh",
        name: "Low Latency Mode (Ultra)",
        description: "Limits CPU render-ahead frame queue to minimize input latency.",
        basic_visible: true,
        default_value: "off",
        options: &[
            DrsOption { value: "off", label: "Off", hex_dword: "0x00000000" },
            DrsOption { value: "on", label: "On (Queue = 1)", hex_dword: "0x00000001" },
            DrsOption { value: "ultra", label: "Ultra (Just-In-Time Pacing)", hex_dword: "0x00000002" },
        ],
    },
    DrsParamSpec {
        id: "ngx_dlss_sr_override",
        hex_id: "0x10E41DF1",
        category: "NGX & Driver Overrides",
        name: "NGX DLSS-SR - Override Mode",
        description: "Substitutes latest driver-signed NGX Super Resolution model without replacing game DLLs.",
        basic_visible: true,
        default_value: "app_controlled",
        options: &[
            DrsOption { value: "app_controlled", label: "Application-controlled", hex_dword: "0x00000000" },
            DrsOption { value: "driver_latest", label: "On — Force Latest Driver NGX Model", hex_dword: "0x00000001" },
        ],
    },
    DrsParamSpec {
        id: "ngx_dlss_sr_preset",
        hex_id: "0x10E41DF3",
        category: "NGX & Driver Overrides",
        name: "NGX DLSS-SR - Forced Render Preset",
        description: "Forces CNN (C/E/F) or DLSS 4/5 Transformer (Preset J / Preset K) profiles globally.",
        basic_visible: false,
        default_value: "app_default",
        options: &[
            DrsOption { value: "app_default", label: "Application Default", hex_dword: "0x00000000" },
            DrsOption { value: "preset_c", label: "Preset C (Fast-Paced CNN)", hex_dword: "0x00000003" },
            DrsOption { value: "preset_e", label: "Preset E (CNN Balanced)", hex_dword: "0x00000005" },
            DrsOption { value: "preset_j", label: "Preset J (Transformer Gen 1)", hex_dword: "0x0000000A" },
            DrsOption { value: "preset_k", label: "Preset K (Transformer Latest)", hex_dword: "0x0000000B" },
        ],
    },
    DrsParamSpec {
        id: "ngx_dlss_rr_preset",
        hex_id: "0x10E41DF5",
        category: "NGX & Driver Overrides",
        name: "NGX DLSS-RR - Ray Reconstruction Preset",
        description: "Forces Transformer Ray Reconstruction Preset D or E for path-traced denoiser stability.",
        basic_visible: false,
        default_value: "app_default",
        options: &[
            DrsOption { value: "app_default", label: "Application Default", hex_dword: "0x00000000" },
            DrsOption { value: "preset_d", label: "Preset D (Transformer Denoiser)", hex_dword: "0x00000004" },
            DrsOption { value: "preset_e", label: "Preset E (Latest Transformer RR)", hex_dword: "0x00000005" },
        ],
    },
    DrsParamSpec {
        id: "ngx_dlss_fg_multi_frame",
        hex_id: "0x10E41DF7",
        category: "NGX & Driver Overrides",
        name: "NGX DLSS-FG - Multi-Frame Count Override",
        description: "Overrides Multi-Frame Generation multiplier (2x / 3x / 4x) on supported RTX GPUs.",
        basic_visible: false,
        default_value: "app_default",
        options: &[
            DrsOption { value: "app_default", label: "Application Default", hex_dword: "0x00000000" },
            DrsOption { value: "2x", label: "2x Frame Generation (1 Interpolated)", hex_dword: "0x00000001" },
            DrsOption { value: "3x", label: "3x Multi-Frame Gen (RTX 50)", hex_dword: "0x00000002" },
            DrsOption { value: "4x", label: "4x Multi-Frame Gen (RTX 50)", hex_dword: "0x00000003" },
        ],
    },
    DrsParamSpec {
        id: "ngx_debug_indicator",
        hex_id: "0x10E41DF9",
        category: "NGX & Driver Overrides",
        name: "NGX DLSS - On-Screen Indicator",
        description: "Toggles official NVIDIA driver bottom-left watermark confirming active DLSS DLL & Preset.",
        basic_visible: false,
        default_value: "off",
        options: &[
            DrsOption { value: "off", label: "Hidden (0x00000000)", hex_dword: "0x00000000" },
            DrsOption { value: "show_all", label: "Enabled — Show Active Preset & Version (0x00000400)", hex_dword: "0x00000400" },
        ],
    },
    DrsParamSpec {
        id: "dldsr_resolution_scale",
        hex_id: "0x00766165",
        category: "Display & Resolution",
        name: "Render Resolution & DLDSR Target",
        description: "Applies AI downsampling (DLDSR 1.78x / 2.25x) or 4.00x DSR super-sampling.",
        basic_visible: true,
        default_value: "native",
        options: &[
            DrsOption { value: "native", label: "Native Display Resolution", hex_dword: "0x00000000" },
            DrsOption { value: "dldsr_178", label: "1.78x DLDSR (AI Downsampling)", hex_dword: "0x00000001" },
            DrsOption { value: "dldsr_225", label: "2.25x DLDSR (AI Downsampling)", hex_dword: "0x00000002" },
            DrsOption { value: "dsr_400", label: "4.00x Legacy DSR", hex_dword: "0x00000010" },
        ],
    },
    DrsParamSpec {
        id: "rtx_hdr",
        hex_id: "0x10835019",
        category: "Display & Resolution",
        name: "RTX HDR (NVIDIA AI Inverse Tone Mapping)",
        description: "Converts SDR games into HDR10 using tensor-accelerated inverse tone mapping.",
        basic_visible: false,
        default_value: "off",
        options: &[
            DrsOption { value: "off", label: "Off", hex_dword: "0x00000000" },
            DrsOption { value: "on_high", label: "Enabled (High Quality De-banding)", hex_dword: "0x00000002" },
        ],
    },
    DrsParamSpec {
        id: "aa_mode_selector",
        hex_id: "0x107EFC5B",
        category: "Antialiasing",
        name: "Antialiasing - Mode",
        description: "Force Off recommended when using ReShade / OptiScaler DX11 depth hooks.",
        basic_visible: true,
        default_value: "app_controlled",
        options: &[
            DrsOption { value: "app_controlled", label: "Application-controlled", hex_dword: "0x00000000" },
            DrsOption { value: "off", label: "Off (Recommended for DX11 Depth Hooks)", hex_dword: "0x00000003" },
            DrsOption { value: "enhance", label: "Enhance the application setting", hex_dword: "0x00000002" },
            DrsOption { value: "override", label: "Override any application setting", hex_dword: "0x00000001" },
        ],
    },
    DrsParamSpec {
        id: "aa_transparency_supersampling",
        hex_id: "0x10D48A85",
        category: "Antialiasing",
        name: "Antialiasing - Transparency Supersampling",
        description: "Sparse Grid Supersampling (SGSSAA) for foliage and alpha-tested edges.",
        basic_visible: false,
        default_value: "off",
        options: &[
            DrsOption { value: "off", label: "Off / Multisampling", hex_dword: "0x00000000" },
            DrsOption { value: "2x_sgssaa", label: "2x Sparse Grid Supersampling", hex_dword: "0x00000018" },
            DrsOption { value: "4x_sgssaa", label: "4x Sparse Grid Supersampling", hex_dword: "0x00000028" },
        ],
    },
    DrsParamSpec {
        id: "anisotropic_filtering",
        hex_id: "0x101E61A9",
        category: "Texture Filtering",
        name: "Anisotropic Filtering",
        description: "Sharpens oblique road and surface textures (16x recommended globally).",
        basic_visible: true,
        default_value: "app_controlled",
        options: &[
            DrsOption { value: "app_controlled", label: "Application-controlled", hex_dword: "0x00000000" },
            DrsOption { value: "8x", label: "8x Anisotropic", hex_dword: "0x00000008" },
            DrsOption { value: "16x", label: "16x Anisotropic", hex_dword: "0x00000010" },
        ],
    },
    DrsParamSpec {
        id: "lod_bias_dx",
        hex_id: "0x00738E8F",
        category: "Texture Filtering",
        name: "Texture Filtering - LOD Bias (DX)",
        description: "Shifts mipmap transition offset (-0.5000 / -1.0000 sharpens supersampled textures).",
        basic_visible: false,
        default_value: "0_000",
        options: &[
            DrsOption { value: "neg_1_000", label: "-1.0000 (Sharp)", hex_dword: "0xFFFFFFF8" },
            DrsOption { value: "neg_0_500", label: "-0.5000 (Crisp)", hex_dword: "0xFFFFFFFC" },
            DrsOption { value: "0_000", label: "+0.0000 (Driver Default)", hex_dword: "0x00000000" },
        ],
    },
    DrsParamSpec {
        id: "power_management_mode",
        hex_id: "0x1057EB71",
        category: "Common & Power",
        name: "Power Management Mode",
        description: "Balances idle power saving versus sustained boost clocks in 3D workloads.",
        basic_visible: true,
        default_value: "normal",
        options: &[
            DrsOption { value: "normal", label: "Normal", hex_dword: "0x00000000" },
            DrsOption { value: "prefer_max", label: "Prefer maximum performance", hex_dword: "0x00000001" },
        ],
    },
    DrsParamSpec {
        id: "shader_cache_size",
        hex_id: "0x00AC8497",
        category: "Common & Power",
        name: "Shader Cache Size",
        description: "Allocates SSD storage for compiled DX12/Vulkan shaders to eliminate stutter.",
        basic_visible: true,
        default_value: "driver_default",
        options: &[
            DrsOption { value: "driver_default", label: "Driver Default (4 GB)", hex_dword: "0x00001000" },
            DrsOption { value: "10gb", label: "10 GB", hex_dword: "0x00002800" },
            DrsOption { value: "unlimited", label: "Unlimited", hex_dword: "0xFFFFFFFF" },
        ],
    },
    DrsParamSpec {
        id: "rebar_feature",
        hex_id: "0x000F00BA",
        category: "Common & Power",
        name: "rBAR - Feature (Resizable BAR)",
        description: "Forces PCIe Resizable BAR aperture access per game profile.",
        basic_visible: false,
        default_value: "off",
        options: &[
            DrsOption { value: "off", label: "Disabled (Driver Whitelist Default)", hex_dword: "0x00000000" },
            DrsOption { value: "enabled", label: "Enabled", hex_dword: "0x00000001" },
        ],
    },
    DrsParamSpec {
        id: "rebar_size_limit",
        hex_id: "0x000F00FF",
        category: "Common & Power",
        name: "rBAR - Size Limit",
        description: "Configures PCIe Resizable BAR memory allocation ceiling.",
        basic_visible: false,
        default_value: "default_1gb",
        options: &[
            DrsOption { value: "default_1gb", label: "1.0 GB (0x40000000)", hex_dword: "0x40000000" },
            DrsOption { value: "2gb", label: "2.0 GB (0x80000000)", hex_dword: "0x80000000" },
            DrsOption { value: "4gb", label: "4.0 GB (0xFFFFFFFF)", hex_dword: "0xFFFFFFFF" },
        ],
    },
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DlssRepoRelease {
    pub kind: String,
    pub binary_name: String,
    pub version: String,
    pub label: String,
    pub cached_locally: bool,
    pub is_new: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpstreamDepRecord {
    pub name: String,
    pub repo: String,
    pub version: String,
    pub artifact: String,
    pub license: String,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanFolder {
    pub launcher: String,
    pub path: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameProfile {
    pub id: String,
    pub title: String,
    pub executable: String,
    pub install_path: String,
    pub launcher: String,
    pub api: String,
    pub has_native_dlss: bool,
    pub is_multiplayer: bool,
    pub anti_cheat_name: Option<String>,
    pub mp_override_unlocked: bool,
    pub dlss5_installed: bool,
    pub dlss5_enabled: bool,
    pub dlss_sr_version: String,
    pub dlss_neural_version: String,
    pub dlss5_stack: Dlss5ModStack,
    pub upscaler_mode: String,
    pub neural_scale_pct: u8,
    pub restored_at: Option<String>,
    pub overrides: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy)]
pub struct GpuSample {
    pub core_clock_mhz: f32,
    pub temp_c: f32,
    pub vram_used_gb: f32,
    pub vram_total_gb: f32,
    pub power_w: f32,
    pub util_pct: f32,
}

#[derive(Serialize, Deserialize)]
pub struct PersistedConfig {
    pub onboarding_completed: bool,
    pub theme: ThemeMode,
    pub dark_variant: DarkVariant,
    pub view_mode: ViewMode,
    pub dpi_scale: DpiScale,
    pub library_layout: LibraryLayout,
    pub distribution_mode: DistributionMode,
    pub rtx_series: RtxSeries,
    pub gpu_preset_optional: bool,
    pub show_dlss_overlay: bool,
    pub weekly_dlss_check: bool,
    pub scan_folders: Vec<ScanFolder>,
    pub games: Vec<GameProfile>,
}

pub struct AppState {
    pub onboarding_completed: bool,
    pub onboarding_step: u8,
    pub active_nav: MainNav,
    pub theme: ThemeMode,
    pub dark_variant: DarkVariant,
    pub view_mode: ViewMode,
    pub dpi_scale: DpiScale,
    pub library_layout: LibraryLayout,
    pub library_search: String,
    pub inspector_search: String,
    pub inspector_category: String,
    pub inspector_modified_only: bool,
    pub active_game_tab: GameTab,
    pub settings_category: SettingsCategory,
    pub distribution_mode: DistributionMode,
    pub rtx_series: RtxSeries,
    pub detected_gpu_name: String,
    pub gpu_preset_optional: bool,
    pub show_dlss_overlay: bool,
    pub weekly_dlss_check: bool,
    pub selected_game_idx: Option<usize>,
    pub dlss_catalog: Vec<DlssRepoRelease>,
    pub dependencies: Vec<UpstreamDepRecord>,
    pub scan_folders: Vec<ScanFolder>,
    pub new_scan_path_input: String,
    pub mp_confirm_dll: bool,
    pub mp_confirm_ban: bool,
    pub mp_confirm_phrase: String,
    pub status_banner: Option<String>,
    pub games: Vec<GameProfile>,
    pub telemetry: VecDeque<GpuSample>,
    pub tick_counter: u64,
}

impl Default for AppState {
    fn default() -> Self {
        let (gpu_name, detected_series) = detect_nvidia_gpu();
        let mut s = Self {
            onboarding_completed: false,
            onboarding_step: 1,
            active_nav: MainNav::Library,
            theme: ThemeMode::Dark,
            dark_variant: DarkVariant::AeroSlate,
            view_mode: ViewMode::Basic,
            dpi_scale: DpiScale::Auto,
            library_layout: LibraryLayout::Grid,
            library_search: String::new(),
            inspector_search: String::new(),
            inspector_category: "All".into(),
            inspector_modified_only: false,
            active_game_tab: GameTab::NvidiaInspector,
            settings_category: SettingsCategory::DlssDownloads,
            distribution_mode: DistributionMode::Portable,
            rtx_series: detected_series,
            detected_gpu_name: gpu_name,
            gpu_preset_optional: true,
            show_dlss_overlay: true,
            weekly_dlss_check: true,
            selected_game_idx: None,
            dlss_catalog: vec![
                DlssRepoRelease {
                    kind: "dlss5_neural".into(),
                    binary_name: "nvngx_dlssnr.dll".into(),
                    version: "5.1.0.2".into(),
                    label: "DLSS 5 Neural Rendering Diffusion Runtime".into(),
                    cached_locally: true,
                    is_new: false,
                },
                DlssRepoRelease {
                    kind: "dlss_sr".into(),
                    binary_name: "nvngx_dlss.dll".into(),
                    version: "310.9.16.0".into(),
                    label: "NVIDIA DLSS 310.9.16 SDK (Preset K)".into(),
                    cached_locally: true,
                    is_new: false,
                },
                DlssRepoRelease {
                    kind: "dlss_fg".into(),
                    binary_name: "nvngx_dlssg.dll".into(),
                    version: "310.9.16.0".into(),
                    label: "Multi-Frame Gen + Optical Flow".into(),
                    cached_locally: true,
                    is_new: false,
                },
                DlssRepoRelease {
                    kind: "dlss_rr".into(),
                    binary_name: "nvngx_dlssd.dll".into(),
                    version: "310.9.1.0".into(),
                    label: "Transformer Ray Reconstruction".into(),
                    cached_locally: false,
                    is_new: false,
                },
            ],
            dependencies: vec![
                UpstreamDepRecord {
                    name: "NVIDIA Official DLSS SDK".into(),
                    repo: "NVIDIA/DLSS".into(),
                    version: "v310.9.16".into(),
                    artifact: "nvngx_dlss.dll / nvngx_dlssg.dll".into(),
                    license: "Direct Client Fetch (No Repo Bundling)".into(),
                    installed: true,
                },
                UpstreamDepRecord {
                    name: "ReShade Add-on Host".into(),
                    repo: "crosire/reshade".into(),
                    version: "v6.3.3".into(),
                    artifact: "dxgi.dll / ReShade64.dll".into(),
                    license: "BSD-3-Clause".into(),
                    installed: true,
                },
                UpstreamDepRecord {
                    name: "OptiScaler DX12 Bridge".into(),
                    repo: "optiscaler/OptiScaler".into(),
                    version: "v0.9.5".into(),
                    artifact: "OptiScaler.dll / OptiScaler.ini".into(),
                    license: "GPL-3.0".into(),
                    installed: true,
                },
                UpstreamDepRecord {
                    name: "DLSS5-Feeder Pipeline".into(),
                    repo: "jlrouzies-fr/DLSS5-Feeder".into(),
                    version: "v2.0.0".into(),
                    artifact: "dlss5-feeder.addon64".into(),
                    license: "MIT".into(),
                    installed: true,
                },
                UpstreamDepRecord {
                    name: "RenoDX ReShade Add-on".into(),
                    repo: "clshortfuse/renodx".into(),
                    version: "v0.14.8".into(),
                    artifact: "renodx.addon64".into(),
                    license: "MIT".into(),
                    installed: true,
                },
                UpstreamDepRecord {
                    name: "LumeniteFX Shaders".into(),
                    repo: "umar-afzaal/LumeniteFX".into(),
                    version: "v2.1.0".into(),
                    artifact: "LumaFlow.fx + LumeniteKernel.fx".into(),
                    license: "Open Source Shaders".into(),
                    installed: true,
                },
            ],
            scan_folders: vec![
                ScanFolder {
                    launcher: "Steam".into(),
                    path: r"C:\Program Files (x86)\Steam\steamapps\common".into(),
                    enabled: true,
                },
                ScanFolder {
                    launcher: "Epic Games".into(),
                    path: r"C:\Program Files\Epic Games".into(),
                    enabled: true,
                },
                ScanFolder {
                    launcher: "Xbox".into(),
                    path: r"C:\XboxGames".into(),
                    enabled: true,
                },
                ScanFolder {
                    launcher: "Battle.net".into(),
                    path: r"C:\Program Files (x86)\Battle.net\Games".into(),
                    enabled: true,
                },
                ScanFolder {
                    launcher: "GOG".into(),
                    path: r"C:\GOG Games".into(),
                    enabled: true,
                },
            ],
            new_scan_path_input: String::new(),
            mp_confirm_dll: false,
            mp_confirm_ban: false,
            mp_confirm_phrase: String::new(),
            status_banner: None,
            games: seeded_games(),
            telemetry: VecDeque::with_capacity(60),
            tick_counter: 0,
        };
        for _ in 0..30 {
            s.sample_gpu_telemetry();
        }
        s.load_persisted_if_present();
        s
    }
}

impl AppState {
    pub fn data_root_dir(&self) -> PathBuf {
        match self.distribution_mode {
            DistributionMode::Portable => PathBuf::from("portable_data"),
            DistributionMode::Installer => {
                if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
                    PathBuf::from(local_app_data).join("ngx-inspector")
                } else {
                    PathBuf::from("portable_data")
                }
            }
        }
    }

    pub fn save_persisted(&self) {
        let dir = self.data_root_dir();
        let _ = fs::create_dir_all(&dir);
        let cfg = PersistedConfig {
            onboarding_completed: self.onboarding_completed,
            theme: self.theme,
            dark_variant: self.dark_variant,
            view_mode: self.view_mode,
            dpi_scale: self.dpi_scale,
            library_layout: self.library_layout,
            distribution_mode: self.distribution_mode,
            rtx_series: self.rtx_series,
            gpu_preset_optional: self.gpu_preset_optional,
            show_dlss_overlay: self.show_dlss_overlay,
            weekly_dlss_check: self.weekly_dlss_check,
            scan_folders: self.scan_folders.clone(),
            games: self.games.clone(),
        };
        if let Ok(json) = serde_json::to_string_pretty(&cfg) {
            let _ = fs::write(dir.join("ngx_state.json"), json);
        }
    }

    pub fn load_persisted_if_present(&mut self) {
        for candidate in [
            PathBuf::from("portable_data/ngx_state.json"),
            std::env::var("LOCALAPPDATA")
                .map(|p| PathBuf::from(p).join("ngx-inspector").join("ngx_state.json"))
                .unwrap_or_else(|_| PathBuf::from("portable_data/ngx_state.json")),
        ] {
            if let Ok(raw) = fs::read_to_string(&candidate) {
                if let Ok(cfg) = serde_json::from_str::<PersistedConfig>(&raw) {
                    self.onboarding_completed = cfg.onboarding_completed;
                    self.theme = cfg.theme;
                    self.dark_variant = cfg.dark_variant;
                    self.view_mode = cfg.view_mode;
                    self.dpi_scale = cfg.dpi_scale;
                    self.library_layout = cfg.library_layout;
                    self.distribution_mode = cfg.distribution_mode;
                    self.rtx_series = cfg.rtx_series;
                    self.gpu_preset_optional = cfg.gpu_preset_optional;
                    self.show_dlss_overlay = cfg.show_dlss_overlay;
                    self.weekly_dlss_check = cfg.weekly_dlss_check;
                    if !cfg.scan_folders.is_empty() {
                        self.scan_folders = cfg.scan_folders;
                    }
                    if !cfg.games.is_empty() {
                        self.games = cfg.games;
                    }
                    break;
                }
            }
        }
    }

    pub fn scan_local_game_directories(&mut self) -> usize {
        let mut known_exes: Vec<String> = self
            .games
            .iter()
            .map(|g| g.executable.to_ascii_lowercase())
            .collect();
        let mut added = 0usize;

        for folder in &self.scan_folders {
            if !folder.enabled {
                continue;
            }
            let root = Path::new(&folder.path);
            if !root.exists() {
                continue;
            }
            if let Ok(entries) = fs::read_dir(root) {
                for entry in entries.flatten().take(64) {
                    let game_dir = entry.path();
                    if !game_dir.is_dir() {
                        continue;
                    }
                    if let Some(exe_path) = find_first_game_exe(&game_dir, 2) {
                        let exe_name = exe_path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("game.exe")
                            .to_string();
                        let lower = exe_name.to_ascii_lowercase();
                        if known_exes.contains(&lower) {
                            continue;
                        }
                        let title = game_dir
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or(&exe_name)
                            .to_string();
                        known_exes.push(lower.clone());
                        self.games.insert(
                            0,
                            GameProfile {
                                id: lower.replace(".exe", ""),
                                title,
                                executable: exe_name,
                                install_path: exe_path
                                    .parent()
                                    .unwrap_or(&game_dir)
                                    .display()
                                    .to_string(),
                                launcher: folder.launcher.clone(),
                                api: "DX12".into(),
                                has_native_dlss: game_dir.join("nvngx_dlss.dll").exists(),
                                is_multiplayer: game_dir.join("EasyAntiCheat").exists()
                                    || game_dir.join("BattlEye").exists(),
                                anti_cheat_name: None,
                                mp_override_unlocked: false,
                                dlss5_installed: false,
                                dlss5_enabled: false,
                                dlss_sr_version: "310.9.16.0".into(),
                                dlss_neural_version: "5.1.0.2".into(),
                                dlss5_stack: Dlss5ModStack::OptiScalerNativeDx12,
                                upscaler_mode: self.rtx_series.recommended_upscaler().into(),
                                neural_scale_pct: self.rtx_series.recommended_scale(),
                                restored_at: None,
                                overrides: BTreeMap::new(),
                            },
                        );
                        added += 1;
                    }
                }
            }
        }
        self.save_persisted();
        added
    }

    pub fn export_game_nip(&self, game_idx: usize) -> Result<PathBuf, String> {
        let game = self.games.get(game_idx).ok_or("Game not found")?;
        let profiles_dir = self.data_root_dir().join("profiles");
        fs::create_dir_all(&profiles_dir).map_err(|e| e.to_string())?;
        let out_path = profiles_dir.join(format!("{}.nip", game.executable.replace(".exe", "")));

        let mut settings_xml = String::new();
        for spec in DRS_CATALOG {
            if let Some(val) = game.overrides.get(spec.id) {
                if val != spec.default_value {
                    if let Some(opt) = spec.options.iter().find(|o| o.value == val) {
                        let dec_id =
                            u32::from_str_radix(spec.hex_id.trim_start_matches("0x"), 16)
                                .unwrap_or(0);
                        let dec_val =
                            u32::from_str_radix(opt.hex_dword.trim_start_matches("0x"), 16)
                                .unwrap_or(0);
                        settings_xml.push_str(&format!(
                            "      <ProfileSetting>\n        <SettingNameInfo>{}</SettingNameInfo>\n        <SettingID>{}</SettingID>\n        <SettingValue>{}</SettingValue>\n        <ValueType>Dword</ValueType>\n      </ProfileSetting>\n",
                            spec.name, dec_id, dec_val
                        ));
                    }
                }
            }
        }

        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"utf-16\"?>\n<ArrayOfProfile>\n  <Profile>\n    <ProfileName>{}</ProfileName>\n    <Executeables>\n      <string>{}</string>\n    </Executeables>\n    <Settings>\n{}    </Settings>\n  </Profile>\n</ArrayOfProfile>\n",
            game.title,
            game.executable.to_ascii_lowercase(),
            settings_xml
        );

        fs::write(&out_path, xml).map_err(|e| e.to_string())?;
        Ok(out_path)
    }

    pub fn update_dlss_versions_non_destructive(&mut self) -> usize {
        let newest_sr = self
            .dlss_catalog
            .iter()
            .find(|d| d.kind == "dlss_sr")
            .map(|d| d.version.clone())
            .unwrap_or_else(|| "310.9.16.0".into());
        let newest_nr = self
            .dlss_catalog
            .iter()
            .find(|d| d.kind == "dlss5_neural")
            .map(|d| d.version.clone())
            .unwrap_or_else(|| "5.2.0.0".into());

        let mut updated = 0usize;
        for g in &mut self.games {
            if g.dlss_sr_version != newest_sr || g.dlss_neural_version != newest_nr {
                g.dlss_sr_version = newest_sr.clone();
                g.dlss_neural_version = newest_nr.clone();
                updated += 1;
            }
        }
        self.save_persisted();
        updated
    }

    pub fn sample_gpu_telemetry(&mut self) {
        self.tick_counter = self.tick_counter.wrapping_add(1);
        let sample = query_nvidia_smi_sample().unwrap_or_else(|| {
            let phase = (self.tick_counter as f32) * 0.35;
            let active_dlss = self
                .games
                .iter()
                .filter(|g| g.dlss5_installed && g.dlss5_enabled)
                .count() as f32;
            let (base_clk, vram_tot) = match self.rtx_series {
                RtxSeries::Rtx30 => (1890.0, 12.0),
                RtxSeries::Rtx40 => (2685.0, 16.0),
                RtxSeries::Rtx50 => (2940.0, 24.0),
            };
            GpuSample {
                core_clock_mhz: base_clk + phase.sin() * 42.0,
                temp_c: 58.0 + active_dlss * 1.6 + (phase * 0.7).cos() * 2.4,
                vram_used_gb: (6.4 + active_dlss * 0.65 + (phase * 0.5).sin() * 0.3)
                    .min(vram_tot - 0.5),
                vram_total_gb: vram_tot,
                power_w: 185.0 + active_dlss * 9.0 + phase.sin() * 11.0,
                util_pct: (68.0 + active_dlss * 4.0 + phase.cos() * 6.0).clamp(12.0, 99.0),
            }
        });

        if self.telemetry.len() >= 60 {
            self.telemetry.pop_front();
        }
        self.telemetry.push_back(sample);
    }
}

fn find_first_game_exe(dir: &Path, depth_left: u8) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                if ext.eq_ignore_ascii_case("exe") {
                    let name = p
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if !name.contains("unins")
                        && !name.contains("crash")
                        && !name.contains("setup")
                        && !name.contains("unitycrash")
                    {
                        return Some(p);
                    }
                }
            }
        } else if p.is_dir() && depth_left > 0 {
            if let Some(found) = find_first_game_exe(&p, depth_left - 1) {
                return Some(found);
            }
        }
    }
    None
}

fn run_nvidia_smi(args: &[&str]) -> Option<String> {
    let mut cmd = Command::new("nvidia-smi");
    cmd.args(args);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn detect_nvidia_gpu() -> (String, RtxSeries) {
    if let Some(name) = run_nvidia_smi(&["--query-gpu=name", "--format=csv,noheader"]) {
        let first = name.lines().next().unwrap_or("NVIDIA GeForce RTX").trim();
        let upper = first.to_ascii_uppercase();
        let series = if upper.contains("RTX 50") {
            RtxSeries::Rtx50
        } else if upper.contains("RTX 30") {
            RtxSeries::Rtx30
        } else {
            RtxSeries::Rtx40
        };
        if !first.is_empty() {
            return (first.to_string(), series);
        }
    }
    (
        "Auto-Matched NVIDIA GeForce RTX 40 Series".into(),
        RtxSeries::Rtx40,
    )
}

fn query_nvidia_smi_sample() -> Option<GpuSample> {
    let line = run_nvidia_smi(&[
        "--query-gpu=clocks.gr,temperature.gpu,memory.used,memory.total,power.draw,utilization.gpu",
        "--format=csv,noheader,nounits",
    ])?;
    let first = line.lines().next()?;
    let parts: Vec<&str> = first.split(',').map(|s| s.trim()).collect();
    if parts.len() < 6 {
        return None;
    }
    Some(GpuSample {
        core_clock_mhz: parts[0].parse().ok()?,
        temp_c: parts[1].parse().ok()?,
        vram_used_gb: parts[2].parse::<f32>().ok()? / 1024.0,
        vram_total_gb: (parts[3].parse::<f32>().ok()? / 1024.0).max(1.0),
        power_w: parts[4].parse().unwrap_or(160.0),
        util_pct: parts[5].parse().unwrap_or(55.0),
    })
}

fn seeded_games() -> Vec<GameProfile> {
    let mut cp_overrides = BTreeMap::new();
    cp_overrides.insert("vsync_control".into(), "force_on".into());
    cp_overrides.insert("anisotropic_filtering".into(), "16x".into());
    cp_overrides.insert("power_management_mode".into(), "prefer_max".into());

    vec![
        GameProfile {
            id: "cyberpunk_2077".into(),
            title: "Cyberpunk 2077".into(),
            executable: "Cyberpunk2077.exe".into(),
            install_path: r"C:\Program Files (x86)\Steam\steamapps\common\Cyberpunk 2077\bin\x64"
                .into(),
            launcher: "Steam".into(),
            api: "DX12".into(),
            has_native_dlss: true,
            is_multiplayer: false,
            anti_cheat_name: None,
            mp_override_unlocked: false,
            dlss5_installed: true,
            dlss5_enabled: true,
            dlss_sr_version: "310.9.16.0".into(),
            dlss_neural_version: "5.1.0.2".into(),
            dlss5_stack: Dlss5ModStack::RenoDxReshadeAddon,
            upscaler_mode: "DLSS Balanced".into(),
            neural_scale_pct: 85,
            restored_at: None,
            overrides: cp_overrides,
        },
        GameProfile {
            id: "alan_wake_2".into(),
            title: "Alan Wake 2".into(),
            executable: "AlanWake2.exe".into(),
            install_path: r"C:\Program Files\Epic Games\AlanWake2".into(),
            launcher: "Epic Games".into(),
            api: "DX12".into(),
            has_native_dlss: true,
            is_multiplayer: false,
            anti_cheat_name: None,
            mp_override_unlocked: false,
            dlss5_installed: true,
            dlss5_enabled: true,
            dlss_sr_version: "310.9.16.0".into(),
            dlss_neural_version: "5.1.0.2".into(),
            dlss5_stack: Dlss5ModStack::OptiScalerNativeDx12,
            upscaler_mode: "DLSS Balanced".into(),
            neural_scale_pct: 85,
            restored_at: None,
            overrides: BTreeMap::new(),
        },
        GameProfile {
            id: "elden_ring".into(),
            title: "Elden Ring".into(),
            executable: "eldenring.exe".into(),
            install_path: r"C:\Program Files (x86)\Steam\steamapps\common\ELDEN RING\Game".into(),
            launcher: "Steam".into(),
            api: "DX12".into(),
            has_native_dlss: false,
            is_multiplayer: true,
            anti_cheat_name: Some("Easy Anti-Cheat (EAC)".into()),
            mp_override_unlocked: false,
            dlss5_installed: false,
            dlss5_enabled: false,
            dlss_sr_version: "310.9.16.0".into(),
            dlss_neural_version: "5.1.0.2".into(),
            dlss5_stack: Dlss5ModStack::Dlss5FeederLumenite,
            upscaler_mode: "DLSS Balanced".into(),
            neural_scale_pct: 85,
            restored_at: None,
            overrides: BTreeMap::new(),
        },
        GameProfile {
            id: "counter_strike_2".into(),
            title: "Counter-Strike 2".into(),
            executable: "cs2.exe".into(),
            install_path:
                r"C:\Program Files (x86)\Steam\steamapps\common\Counter-Strike Global Offensive\game\bin\win64"
                    .into(),
            launcher: "Steam".into(),
            api: "DX11".into(),
            has_native_dlss: false,
            is_multiplayer: true,
            anti_cheat_name: Some("Valve Anti-Cheat (VAC Live)".into()),
            mp_override_unlocked: false,
            dlss5_installed: false,
            dlss5_enabled: false,
            dlss_sr_version: "310.9.16.0".into(),
            dlss_neural_version: "5.1.0.2".into(),
            dlss5_stack: Dlss5ModStack::OptiScalerDx12Bridge,
            upscaler_mode: "DLSS Performance".into(),
            neural_scale_pct: 75,
            restored_at: None,
            overrides: BTreeMap::new(),
        },
        GameProfile {
            id: "witcher_3_dx11".into(),
            title: "The Witcher 3: Wild Hunt (DX11)".into(),
            executable: "witcher3.exe".into(),
            install_path: r"C:\GOG Games\The Witcher 3 Wild Hunt GOTY\bin\x64".into(),
            launcher: "GOG".into(),
            api: "DX11".into(),
            has_native_dlss: false,
            is_multiplayer: false,
            anti_cheat_name: None,
            mp_override_unlocked: false,
            dlss5_installed: false,
            dlss5_enabled: false,
            dlss_sr_version: "310.9.16.0".into(),
            dlss_neural_version: "5.1.0.2".into(),
            dlss5_stack: Dlss5ModStack::OptiScalerDx12Bridge,
            upscaler_mode: "DLSS Balanced".into(),
            neural_scale_pct: 85,
            restored_at: None,
            overrides: BTreeMap::new(),
        },
        GameProfile {
            id: "doom_eternal".into(),
            title: "DOOM Eternal".into(),
            executable: "DOOMEternalx64vk.exe".into(),
            install_path: r"C:\XboxGames\DOOM Eternal\Content".into(),
            launcher: "Xbox".into(),
            api: "Vulkan".into(),
            has_native_dlss: true,
            is_multiplayer: false,
            anti_cheat_name: None,
            mp_override_unlocked: false,
            dlss5_installed: false,
            dlss5_enabled: false,
            dlss_sr_version: "310.9.16.0".into(),
            dlss_neural_version: "5.1.0.2".into(),
            dlss5_stack: Dlss5ModStack::OptiScalerDx12Bridge,
            upscaler_mode: "DLSS Quality".into(),
            neural_scale_pct: 85,
            restored_at: None,
            overrides: BTreeMap::new(),
        },
    ]
}
