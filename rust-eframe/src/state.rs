use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode {
    Basic,
    Advanced,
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
    ArtworkAndTheme,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SettingsCategory {
    DlssDownloads,
    DpiAndTheme,
    GameScanner,
    HardwareAndPortable,
    EframeSource,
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
    /// Resolves automatic Windows DPI scale from native OS `pixels_per_point` & monitor width,
    /// while preserving manual preset overrides.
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DlssRepoRelease {
    pub binary_name: String,
    pub version: String,
    pub cached_locally: bool,
    pub is_new: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameProfile {
    pub id: String,
    pub title: String,
    pub executable: String,
    pub steam_app_id: Option<String>,
    pub is_multiplayer: bool,
    pub mp_override_unlocked: bool,
    pub dlss5_enabled: bool,
    pub dlss5_stack: Dlss5ModStack,
    pub neural_scale_pct: u8,
    pub overrides: BTreeMap<String, String>,
}

pub struct AppState {
    pub theme: ThemeMode,
    pub view_mode: ViewMode,
    pub dpi_scale: DpiScale,
    pub library_layout: LibraryLayout,
    pub active_game_tab: GameTab,
    pub settings_category: SettingsCategory,
    pub in_settings: bool,
    pub selected_game_idx: Option<usize>,
    pub dlss_catalog: Vec<DlssRepoRelease>,
    pub games: Vec<GameProfile>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            view_mode: ViewMode::Basic,
            dpi_scale: DpiScale::Auto,
            library_layout: LibraryLayout::Grid,
            active_game_tab: GameTab::NvidiaInspector,
            settings_category: SettingsCategory::DlssDownloads,
            in_settings: false,
            selected_game_idx: None,
            dlss_catalog: vec![
                DlssRepoRelease {
                    binary_name: "nvngx_dlss5_nr.dll".into(),
                    version: "5.1.0.2".into(),
                    cached_locally: true,
                    is_new: false,
                },
                DlssRepoRelease {
                    binary_name: "nvngx_dlss.dll".into(),
                    version: "310.2.1.0".into(),
                    cached_locally: true,
                    is_new: false,
                },
            ],
            games: vec![GameProfile {
                id: "cp2077".into(),
                title: "Cyberpunk 2077".into(),
                executable: "Cyberpunk2077.exe".into(),
                steam_app_id: Some("1091500".into()),
                is_multiplayer: false,
                mp_override_unlocked: false,
                dlss5_enabled: true,
                dlss5_stack: Dlss5ModStack::RenoDxReshadeAddon,
                neural_scale_pct: 85,
                overrides: BTreeMap::new(),
            }],
        }
    }
}
