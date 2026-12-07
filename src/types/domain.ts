export type GraphicsApi = 'DX12' | 'DX11' | 'Vulkan' | 'DX9_10';

export type LauncherName =
  | 'Steam'
  | 'Epic Games'
  | 'Xbox'
  | 'Battle.net'
  | 'GOG'
  | 'EA App'
  | 'Ubisoft Connect'
  | 'Rockstar Games'
  | 'Custom';

export type LibraryLayoutMode = 'grid' | 'list' | 'detailed';
export type GridDensity = 'comfortable' | 'compact' | 'dense';
export type WorkspaceWidth = 'contained' | 'wide' | 'full';
export type ViewComplexity = 'basic' | 'advanced';
export type ThemeMode = 'light' | 'dark';
export type DarkThemeVariant = 'obsidian' | 'slate' | 'graphite' | 'acrylic_dark';
export type AeroEffectLevel = 'off' | 'subtle' | 'mica' | 'acrylic';
export type DpiMode = 'auto' | 100 | 125 | 150 | 175 | 200;
export type DistributionMode = 'portable' | 'installer';
export type LibrarySortBy = 'title_asc' | 'title_desc' | 'recent' | 'launcher' | 'status';

export type MainNavTab = 'library' | 'presets' | 'monitor' | 'settings';
export type GameDetailTab = 'inspector' | 'dlss5' | 'customization';
export type SettingsCategory =
  | 'dlss_downloads'
  | 'dpi_theme'
  | 'scanner'
  | 'hardware_setup';

export type GpuSeries = 'RTX 30' | 'RTX 40' | 'RTX 50';

/**
 * Broad RTX GPU series specification (RTX 30 Ampere, RTX 40 Ada Lovelace, RTX 50 Blackwell).
 * Auto-selected from installed hardware while remaining optional so users can customize scaling freely.
 */
export interface RtxGpuSpec {
  id: 'rtx_30_series' | 'rtx_40_series' | 'rtx_50_series';
  name: string;
  series: GpuSeries;
  architecture: 'Ampere' | 'Ada Lovelace' | 'Blackwell';
  vramGb: number;
  tensorCoresGen: string;
  baseClockMhz: number;
  boostClockMhz: number;
  memoryClockMhz: number;
  tdpWatts: number;
  supportsHardwareOpticalFlowFg: boolean;
  supportsMultiFrameGen: boolean;
  recommendedUpscaler: UpscalerMode;
  recommendedNeuralScale: NeuralModelScale;
  recommendedFgProfile: Nexus222FgMode;
}

export type DlssDllKind = 'dlss_sr' | 'dlss_fg' | 'dlss_rr' | 'dlss5_neural';

export interface DlssVersionRecord {
  id: string;
  kind: DlssDllKind;
  binaryName: string;
  version: string;
  architectureLabel: string;
  releaseDate: string;
  sizeMb: number;
  sha256Prefix: string;
  sourceUrl?: string;
  cachedLocally: boolean;
  isLatestOnline?: boolean;
  isNewRelease?: boolean;
  changelog: string;
}

export type DependencyId =
  | 'nvidia_dlss_sdk'
  | 'reshade_addon'
  | 'optiscaler'
  | 'dlss5_feeder'
  | 'renodx'
  | 'lumenite_fx';

export interface ModDependencyRecord {
  id: DependencyId;
  name: string;
  version: string;
  binaryOrShader: string;
  url: string;
  githubRepo: string;
  licenseLabel: string;
  roleDescription: string;
  installed: boolean;
  fetchedFromUpstreamAt?: string;
}

export type Dlss5StackId =
  | 'renodx'
  | 'optiscaler_native'
  | 'dlss5_feeder_lumenite'
  | 'optiscaler_dx12_bridge'
  | 'dlss5_dx11_bridge'
  | 'gitc_lumenite_traa'
  | 'dxvk_dlss5_feeder';

export type UpscalerMode =
  | 'DLSS Performance'
  | 'DLSS Balanced'
  | 'DLSS Quality'
  | 'DLAA';

export type NeuralModelScale = 50 | 67 | 75 | 85 | 100;

export type Nexus222FgMode =
  | 'off'
  | 'native_2x'
  | 'nexus222_fsr3_bridge'
  | 'nexus222_low_latency'
  | 'blackwell_mfg_3x'
  | 'blackwell_mfg_4x';

export type ExeArchitecture = 'x64' | 'x86';

export type Dlss5InstallStatus =
  | 'verified'
  | 'external_detected'
  | 'files_changed'
  | 'incomplete'
  | 'not_installed';

export type ModLoadedStatus = 'loaded' | 'not_verified' | 'error';
export type NeuralVerifiedStatus = 'verified' | 'not_verified' | 'error';

export interface GameDlss5Settings {
  enabled: boolean;
  installed: boolean;
  selectedDlssSrVersion: string;
  selectedDlssFgVersion: string;
  selectedDlssNeuralVersion: string;
  overrideStack: Dlss5StackId;
  upscalerMode: UpscalerMode;
  neuralModelScale: NeuralModelScale;
  nexus222FgMode: Nexus222FgMode;
  nexus222PerfProfile: 'Throughput Priority' | 'Balanced Pacing' | 'Visual Fidelity';
  disableInGameMsaaConfirmed: boolean;
  multiplayerOverrideUnlocked: boolean;
  installedFiles: string[];
  originalStateBackedUp: boolean;
  restoredToOriginalAt?: string;
  installStatus?: Dlss5InstallStatus;
  detectedStackLabel?: string;
  missingFiles?: string[];
  changedFiles?: string[];
  inGameHotkeys?: string[];
  modLoadedStatus?: ModLoadedStatus;
  modLoadedDetail?: string;
  neuralVerifiedStatus?: NeuralVerifiedStatus;
  neuralVerifiedDetail?: string;
  lastVerifiedAt?: string;
  lastError?: string;
}

export type InspectorCategory =
  | 'Sync & Refresh'
  | 'NGX & Driver Overrides'
  | 'Display & Resolution'
  | 'Antialiasing'
  | 'Texture Filtering'
  | 'Common & Power';

export interface ParameterOption {
  value: string;
  label: string;
  hexDword: string;
}

export interface InspectorParameter {
  id: string;
  hexSettingId: string;
  category: InspectorCategory;
  name: string;
  basicLabel: string;
  basicDescription: string;
  advancedNote: string;
  visibility: 'both' | 'advanced';
  defaultValue: string;
  valueType: 'Dword' | 'Qword' | 'String' | 'AnsiString' | 'Binary';
  options: ParameterOption[];
}

export interface DetectedDlssVersions {
  srVersion?: string;
  fgVersion?: string;
  rrVersion?: string;
  srPath?: string;
  fgPath?: string;
  rrPath?: string;
  hasSwappedBackup: boolean;
}

export type TitleThemeAccent = 'default' | 'emerald' | 'sky' | 'amber' | 'rose' | 'violet';

export interface GameProfile {
  id: string;
  title: string;
  executable: string;
  installPath: string;
  launcher: LauncherName;
  steamAppId?: string;
  customArtworkUrl?: string;
  artworkPalette: [string, string, string];
  titleAccent: TitleThemeAccent;
  api: GraphicsApi;
  exeArchitecture?: ExeArchitecture;
  hasNativeDlss: boolean;
  isMultiplayer: boolean;
  antiCheatName?: string;
  genre: string;
  driverOverrides: Record<string, string>;
  dlss5: GameDlss5Settings;
  detectedDlssVersions?: DetectedDlssVersions;
  lastModified: string;
}

export interface ScanFolderEntry {
  id: string;
  launcher: LauncherName;
  path: string;
  enabled: boolean;
  detectedTitles: number;
  existsOnDisk?: boolean;
}

export interface OnlinePreset {
  id: string;
  title: string;
  targetGameTitle: string;
  targetExecutable: string;
  author: string;
  downloads: number;
  targetSeries: GpuSeries | 'All RTX';
  api: GraphicsApi;
  isMultiplayerSafe: boolean;
  description: string;
  driverOverrides: Record<string, string>;
  dlss5Patch?: Partial<GameDlss5Settings>;
}

export interface GpuTelemetrySample {
  timestampLabel: string;
  elapsedSec: number;
  coreClockMhz: number;
  memoryClockMhz: number;
  tempC: number;
  hotspotTempC?: number | null;
  vramUsedGb: number;
  gpuUtilPct: number;
  memUtilPct?: number | null;
  powerW: number;
  powerLimitW?: number | null;
  pstate?: string | null;
  frameTimeMs?: number | null;
}
