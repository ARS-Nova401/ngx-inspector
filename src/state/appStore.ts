import {
  DISCOVERABLE_SCAN_GAMES,
  INITIAL_DEPENDENCIES,
  INITIAL_DLSS_CATALOG,
  INITIAL_GAMES,
  INITIAL_SCAN_FOLDERS,
  RTX_GPU_DATABASE,
  UPSTREAM_NEW_DLSS_RELEASES,
} from '../data/catalog';
import type {
  AeroEffectLevel,
  DarkThemeVariant,
  DependencyId,
  DetectedDlssVersions,
  Dlss5InstallStatus,
  Dlss5StackId,
  DlssDllKind,
  DlssVersionRecord,
  DpiMode,
  DistributionMode,
  ExeArchitecture,
  GameDetailTab,
  GameDlss5Settings,
  GameProfile,
  GraphicsApi,
  GridDensity,
  LauncherName,
  LibraryLayoutMode,
  LibrarySortBy,
  MainNavTab,
  ModDependencyRecord,
  ModLoadedStatus,
  NeuralModelScale,
  NeuralVerifiedStatus,
  Nexus222FgMode,
  OnlinePreset,
  RtxGpuSpec,
  ScanFolderEntry,
  SettingsCategory,
  ThemeMode,
  TitleThemeAccent,
  UpscalerMode,
  ViewComplexity,
  WorkspaceWidth,
} from '../types/domain';
import {
  DLSS5_MOD_STACKS,
  applyUpstreamGithubReleaseTags,
  buildInstalledFilesManifest,
  getApiStackGuidance,
  getMissingStackDependencies,
  mergeOnlineDlssCatalog,
  uninstallAndRestoreOriginalDlss5,
  updateGamesDlssVersionsNonDestructively,
} from '../utils/dlss5Engine';
import { type BackupEntry, validateClientRegistryUrl } from '../utils/drsPresets';

export interface AppState {
  activeNav: MainNavTab;
  selectedGameId: string | null;
  activeGameTab: GameDetailTab;
  activeSettingsCategory: SettingsCategory;

  // First-start onboarding walkthrough & quick setup
  onboardingCompleted: boolean;

  // Library & workspace layout controls
  libraryLayout: LibraryLayoutMode;
  gridDensity: GridDensity;
  workspaceWidth: WorkspaceWidth;
  librarySearch: string;
  libraryLauncherFilter: LauncherName | 'All';
  libraryApiFilter: GameProfile['api'] | 'All';
  libraryDlssFilter: boolean;
  librarySort: LibrarySortBy;

  // Display, Theme, Aero & High-DPI
  theme: ThemeMode;
  darkVariant: DarkThemeVariant;
  aeroEffect: AeroEffectLevel;
  dpiMode: DpiMode;
  viewComplexity: ViewComplexity;

  // Broad RTX GPU Series (auto-detected) + Real Detected VRAM + Optional Preset Toggle
  selectedGpuId: RtxGpuSpec['id'];
  selectedGpuIndex: number;
  detectedGpuAdapterName: string;
  detectedGpuVramGb: number | null;
  gpuPresetOptionalEnabled: boolean;
  distributionMode: DistributionMode;

  // Toggleable HUD Overlays & Detached Always-on-Top Window
  showDlssOverlay: boolean;
  showPerfOverlay: boolean;
  detachedHudOpen: boolean;

  // Weekly Official NVIDIA/DLSS GitHub Releases Auto-Check
  weeklyDlssAutoUpdate: boolean;
  lastDlssCheckEpochMs: number;
  lastDlssRepoCheck: string;
  newlyFoundDlssCount: number;
  lastDlssUpdatedProfilesCount: number | null;

  // Collections
  games: GameProfile[];
  lastRemovedGame: GameProfile | null;
  dlssCatalog: DlssVersionRecord[];
  dependencies: ModDependencyRecord[];
  scanFolders: ScanFolderEntry[];
  lastScanAddedCount: number | null;

  // v0.8.0 Profile Hub, DRS Presets & Remote Sync
  monitorRefreshRateHz: number;
  profileRegistryUrls: string[];
  profileBackupsPreview: BackupEntry[];
}

export type AppAction =
  | { type: 'SET_NAV'; nav: MainNavTab }
  | { type: 'OPEN_GAME_PAGE'; gameId: string; initialTab?: GameDetailTab }
  | { type: 'CLOSE_GAME_PAGE' }
  | { type: 'SET_GAME_TAB'; tab: GameDetailTab }
  | { type: 'SET_SETTINGS_CATEGORY'; category: SettingsCategory }
  | { type: 'COMPLETE_ONBOARDING' }
  | { type: 'OPEN_ONBOARDING' }
  | { type: 'SET_LIBRARY_LAYOUT'; layout: LibraryLayoutMode }
  | { type: 'SET_GRID_DENSITY'; density: GridDensity }
  | { type: 'SET_WORKSPACE_WIDTH'; width: WorkspaceWidth }
  | { type: 'SET_LIBRARY_SEARCH'; query: string }
  | { type: 'SET_LIBRARY_LAUNCHER'; launcher: LauncherName | 'All' }
  | { type: 'SET_LIBRARY_API'; api: GameProfile['api'] | 'All' }
  | { type: 'SET_LIBRARY_DLSS_FILTER'; enabled: boolean }
  | { type: 'SET_LIBRARY_SORT'; sort: LibrarySortBy }
  | { type: 'SET_THEME'; theme: ThemeMode }
  | { type: 'SET_DARK_VARIANT'; variant: DarkThemeVariant }
  | { type: 'SET_AERO_EFFECT'; effect: AeroEffectLevel }
  | { type: 'SET_DPI_MODE'; dpiMode: DpiMode }
  | { type: 'SET_VIEW_COMPLEXITY'; complexity: ViewComplexity }
  | {
      type: 'SET_SELECTED_GPU';
      gpuId: RtxGpuSpec['id'];
      detectedAdapterName?: string;
      detectedVramGb?: number | null;
    }
  | { type: 'SET_SELECTED_GPU_INDEX'; gpuIndex: number }
  | { type: 'SET_GPU_PRESET_OPTIONAL'; enabled: boolean }
  | { type: 'SET_DISTRIBUTION_MODE'; mode: DistributionMode }
  | { type: 'SET_SHOW_DLSS_OVERLAY'; visible: boolean }
  | { type: 'SET_SHOW_PERF_OVERLAY'; visible: boolean }
  | { type: 'SET_DETACHED_HUD_OPEN'; open: boolean }
  | { type: 'SET_WEEKLY_DLSS_AUTO_UPDATE'; enabled: boolean }
  | {
      type: 'UPDATE_GAME_DRIVER_SETTING';
      gameId: string;
      paramId: string;
      defaultVal: string;
      value: string;
      timestamp: string;
    }
  | { type: 'RESET_GAME_DRIVER_SETTINGS'; gameId: string; timestamp: string }
  | {
      type: 'IMPORT_GAME_DRIVER_OVERRIDES';
      gameId: string;
      overrides: Record<string, string>;
      timestamp: string;
    }
  | { type: 'UPDATE_GAME_DLSS5'; gameId: string; patch: Partial<GameDlss5Settings>; timestamp: string }
  | { type: 'INSTALL_GAME_DLSS5'; gameId: string; timestamp: string }
  | {
      type: 'UNINSTALL_GAME_DLSS5';
      gameId: string;
      resetDriverDrs?: boolean;
      timestamp: string;
    }
  | { type: 'APPLY_GPU_OPTIMAL_DLSS5'; gameId: string; timestamp: string }
  | {
      type: 'UPDATE_GAME_CUSTOMIZATION';
      gameId: string;
      customArtworkUrl?: string;
      steamAppId?: string;
      titleAccent?: TitleThemeAccent;
      timestamp: string;
    }
  | {
      type: 'SET_GAME_DLSS_VERSIONS';
      gameId: string;
      versions: DetectedDlssVersions;
      timestamp?: string;
    }
  | { type: 'SYNC_ONLINE_PRESET'; preset: OnlinePreset; timestamp: string }
  | { type: 'TOGGLE_CACHE_DLSS_VERSION'; versionId: string; cached: boolean }
  | {
      type: 'CHECK_ONLINE_DLSS_UPDATES';
      extraFetched?: DlssVersionRecord[];
      timestamp: string;
      epochMs: number;
    }
  | {
      type: 'UPDATE_DLSS_VERSIONS_NON_DESTRUCTIVE';
      targetGameId?: string;
      timestamp: string;
    }
  | { type: 'SET_DEPENDENCY_INSTALLED'; dependencyId: DependencyId; installed: boolean }
  | { type: 'INSTALL_ALL_DEPENDENCIES' }
  | {
      type: 'SYNC_UPSTREAM_DEPENDENCIES';
      resolvedTagsByRepo: Record<string, string>;
      timestamp: string;
      markMatchedInstalled?: boolean;
    }
  | { type: 'ADD_SCAN_FOLDER'; path: string; launcher: LauncherName }
  | { type: 'REMOVE_SCAN_FOLDER'; folderId: string }
  | { type: 'SET_SCAN_FOLDERS'; folders: ScanFolderEntry[] }
  | { type: 'TOGGLE_SCAN_FOLDER'; folderId: string }
  | { type: 'RUN_GAME_SCANNER'; timestamp: string }
  | {
      type: 'MERGE_SCANNED_GAMES';
      scannedGames: GameProfile[];
      folderCounts: Record<string, number>;
      timestamp: string;
    }
  | { type: 'APPEND_STREAMED_SCAN_GAME'; game: GameProfile; timestamp: string }
  | { type: 'APPEND_STREAMED_SCAN_GAMES_BATCH'; games: GameProfile[]; timestamp: string }
  | { type: 'ADD_SINGLE_GAME'; game: GameProfile }
  | { type: 'REMOVE_GAME'; gameId: string }
  | { type: 'RESTORE_REMOVED_GAME' }
  | { type: 'DISMISS_REMOVED_GAME' }
  | { type: 'LOAD_DEMO_LIBRARY' }
  | { type: 'HYDRATE_PERSISTED_STATE'; payload: Partial<AppState> }
  | {
      type: 'APPLY_DISK_CACHE_INVENTORY';
      cachedDlssVersions: string[];
      cachedDependencyIds: string[];
    }
  | {
      type: 'SET_GAME_DLSS5_DISK_STATE';
      gameId: string;
      installed: boolean;
      installedFiles: string[];
      originalStateBackedUp: boolean;
      restoredToOriginalAt?: string;
      exeArchitecture?: ExeArchitecture;
      installStatus?: Dlss5InstallStatus;
      detectedStackLabel?: string;
      missingFiles?: string[];
      changedFiles?: string[];
      inGameHotkeys?: string[];
      modLoadedStatus?: ModLoadedStatus;
      modLoadedDetail?: string;
      neuralVerifiedStatus?: NeuralVerifiedStatus;
      neuralVerifiedDetail?: string;
      detectedDlssVersions?: DetectedDlssVersions;
      lastError?: string;
      timestamp: string;
    }
  | { type: 'SET_GAME_LAST_ERROR'; gameId: string; error?: string }
  | { type: 'SET_MONITOR_REFRESH_RATE'; hz: number }
  | { type: 'ADD_PROFILE_REGISTRY_URL'; url: string }
  | { type: 'REMOVE_PROFILE_REGISTRY_URL'; url: string }
  | { type: 'ADD_PREVIEW_PROFILE_BACKUP'; entry: BackupEntry }
  | { type: 'REMOVE_PREVIEW_PROFILE_BACKUP'; backupPath: string };

export function createInitialAppState(options?: {
  detectedGpuId?: RtxGpuSpec['id'];
  detectedAdapterName?: string;
  detectedVramGb?: number | null;
  skipOnboarding?: boolean;
  includeDemoGames?: boolean;
  includeDemoCatalog?: boolean;
}): AppState {
  const includeDemoCatalog = options?.includeDemoCatalog ?? true;
  return {
    activeNav: 'library',
    selectedGameId: null,
    activeGameTab: 'dlss5',
    activeSettingsCategory: 'dlss_downloads',

    onboardingCompleted: options?.skipOnboarding ?? false,

    libraryLayout: 'grid',
    gridDensity: 'comfortable',
    workspaceWidth: 'wide',
    librarySearch: '',
    libraryLauncherFilter: 'All',
    libraryApiFilter: 'All',
    libraryDlssFilter: false,
    librarySort: 'title_asc',

    theme: 'dark',
    darkVariant: 'slate',
    aeroEffect: 'mica',
    dpiMode: 'auto',
    viewComplexity: 'basic',

    selectedGpuId: options?.detectedGpuId ?? 'rtx_40_series',
    selectedGpuIndex: 0,
    detectedGpuAdapterName:
      options?.detectedAdapterName ?? 'Auto-Matched RTX 40 Series (Ada Lovelace)',
    detectedGpuVramGb: options?.detectedVramGb ?? null,
    gpuPresetOptionalEnabled: true,
    distributionMode: 'portable',

    showDlssOverlay: true,
    showPerfOverlay: false,
    detachedHudOpen: false,

    weeklyDlssAutoUpdate: true,
    lastDlssCheckEpochMs: Date.parse('2026-11-28T10:00:00Z'),
    lastDlssRepoCheck: '2026-11-28 10:00',
    newlyFoundDlssCount: 0,
    lastDlssUpdatedProfilesCount: null,

    // Clean install: never ship pre-seeded fake games by default on GitHub / desktop releases
    games: options?.includeDemoGames ? INITIAL_GAMES : [],
    lastRemovedGame: null,
    dlssCatalog: includeDemoCatalog
      ? INITIAL_DLSS_CATALOG
      : INITIAL_DLSS_CATALOG.map((item) => ({ ...item, cachedLocally: false })),
    dependencies: includeDemoCatalog
      ? INITIAL_DEPENDENCIES
      : INITIAL_DEPENDENCIES.map((dep) => ({ ...dep, installed: false })),
    scanFolders: INITIAL_SCAN_FOLDERS,
    lastScanAddedCount: null,

    monitorRefreshRateHz: 144,
    profileRegistryUrls: [],
    profileBackupsPreview: [],
  };
}

const VALID_LAUNCHERS = new Set<LauncherName>([
  'Steam',
  'Epic Games',
  'Xbox',
  'Battle.net',
  'GOG',
  'EA App',
  'Ubisoft Connect',
  'Rockstar Games',
  'Custom',
]);
const VALID_APIS = new Set<GraphicsApi>(['DX12', 'DX11', 'Vulkan', 'DX9_10']);
const VALID_ACCENTS = new Set<TitleThemeAccent>([
  'default',
  'emerald',
  'sky',
  'amber',
  'rose',
  'violet',
]);
const VALID_UPSCALERS = new Set<UpscalerMode>([
  'DLSS Performance',
  'DLSS Balanced',
  'DLSS Quality',
  'DLAA',
]);
const VALID_NEURAL_SCALES = new Set<NeuralModelScale>([50, 67, 75, 85, 100]);
const VALID_FG_MODES = new Set<Nexus222FgMode>([
  'off',
  'native_2x',
  'nexus222_fsr3_bridge',
  'nexus222_low_latency',
  'blackwell_mfg_3x',
  'blackwell_mfg_4x',
]);
const VALID_PERF_PROFILES = new Set<GameDlss5Settings['nexus222PerfProfile']>([
  'Throughput Priority',
  'Balanced Pacing',
  'Visual Fidelity',
]);
const VALID_INSTALL_STATUSES = new Set<Dlss5InstallStatus>([
  'verified',
  'external_detected',
  'files_changed',
  'incomplete',
  'not_installed',
]);
const VALID_MOD_LOADED_STATUSES = new Set<ModLoadedStatus>(['loaded', 'not_verified', 'error']);
const VALID_NEURAL_STATUSES = new Set<NeuralVerifiedStatus>([
  'verified',
  'not_verified',
  'error',
]);
const VALID_LIBRARY_SORTS = new Set<LibrarySortBy>([
  'title_asc',
  'title_desc',
  'recent',
  'launcher',
  'status',
]);
const VALID_DLSS_KINDS = new Set<DlssDllKind>([
  'dlss_sr',
  'dlss_fg',
  'dlss_rr',
  'dlss5_neural',
]);

function filterStringArray(input: unknown): string[] {
  if (!Array.isArray(input)) return [];
  return input.filter((v): v is string => typeof v === 'string' && v.trim().length > 0);
}

function normalizeInstallKey(installPath: string, executable: string): string {
  const normPath = installPath.trim().replace(/\//g, '\\').replace(/\\+$/, '').toLowerCase();
  const normExe = executable.trim().toLowerCase();
  return `${normPath}::${normExe}`;
}

function shortDeterministicHash(seed: string): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < seed.length; i += 1) {
    h ^= seed.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h.toString(16).padStart(8, '0').slice(0, 6);
}

/**
 * Deduplicates identical `installPath::executable` entries and guarantees every `GameProfile.id`
 * is globally unique (even when a user has two installs of the same title across drives `F:\` and `G:\`
 * or hydrates a legacy v0.6.0 `ngx_state.json`), preventing React Grid reconciliation collisions.
 */
export function deduplicateAndDisambiguateGames(games: GameProfile[]): GameProfile[] {
  const seenInstallKeys = new Set<string>();
  const usedIds = new Set<string>();
  const result: GameProfile[] = [];

  for (const game of games) {
    const installKey = normalizeInstallKey(game.installPath, game.executable);
    if (seenInstallKeys.has(installKey)) {
      continue;
    }
    seenInstallKeys.add(installKey);

    let uniqueId = game.id.trim() || `game_${shortDeterministicHash(installKey)}`;
    if (usedIds.has(uniqueId)) {
      uniqueId = `${uniqueId}_${shortDeterministicHash(installKey)}`;
      let suffix = 2;
      while (usedIds.has(uniqueId)) {
        uniqueId = `${game.id.trim()}_${shortDeterministicHash(installKey)}_${suffix}`;
        suffix += 1;
      }
    }
    usedIds.add(uniqueId);
    result.push(uniqueId === game.id ? game : { ...game, id: uniqueId });
  }

  return result;
}

/**
 * Sanitizes a raw or legacy persisted GameProfile from %LOCALAPPDATA%\ngx-inspector\ngx_state.json
 * or localStorage so missing fields (artworkPalette, dlss5, overrideStack, driverOverrides) can
 * never throw a runtime TypeError on hydration.
 */
export function sanitizeGameProfile(raw: unknown): GameProfile | null {
  if (!raw || typeof raw !== 'object') return null;
  const g = raw as Record<string, unknown>;

  const title = typeof g.title === 'string' ? g.title.trim() : '';
  const executable = typeof g.executable === 'string' ? g.executable.trim() : '';
  const installPath = typeof g.installPath === 'string' ? g.installPath.trim() : '';
  if (!title || !executable) return null;

  const id =
    typeof g.id === 'string' && g.id.trim().length > 0
      ? g.id.trim()
      : `${title.toLowerCase().replace(/[^a-z0-9]+/g, '_')}_${executable.toLowerCase().replace(/[^a-z0-9]+/g, '_')}`;

  const launcher: LauncherName =
    typeof g.launcher === 'string' && VALID_LAUNCHERS.has(g.launcher as LauncherName)
      ? (g.launcher as LauncherName)
      : 'Custom';

  const api: GraphicsApi =
    typeof g.api === 'string' && VALID_APIS.has(g.api as GraphicsApi)
      ? (g.api as GraphicsApi)
      : 'DX12';

  const hasNativeDlss = Boolean(g.hasNativeDlss);
  const isMultiplayer = Boolean(g.isMultiplayer);

  const artworkPalette: [string, string, string] =
    Array.isArray(g.artworkPalette) &&
    g.artworkPalette.length === 3 &&
    typeof g.artworkPalette[0] === 'string' &&
    typeof g.artworkPalette[1] === 'string' &&
    typeof g.artworkPalette[2] === 'string' &&
    g.artworkPalette[0].trim().length > 0 &&
    g.artworkPalette[1].trim().length > 0 &&
    g.artworkPalette[2].trim().length > 0
      ? [g.artworkPalette[0], g.artworkPalette[1], g.artworkPalette[2]]
      : ['#0f172a', '#1e293b', '#65a30d'];

  const titleAccent: TitleThemeAccent =
    typeof g.titleAccent === 'string' && VALID_ACCENTS.has(g.titleAccent as TitleThemeAccent)
      ? (g.titleAccent as TitleThemeAccent)
      : 'default';

  const driverOverrides: Record<string, string> = {};
  if (g.driverOverrides && typeof g.driverOverrides === 'object' && !Array.isArray(g.driverOverrides)) {
    for (const [k, v] of Object.entries(g.driverOverrides as Record<string, unknown>)) {
      if (typeof k === 'string' && typeof v === 'string') {
        driverOverrides[k] = v;
      }
    }
  }

  const guidance = getApiStackGuidance(api, hasNativeDlss);
  const rawDlss5 =
    g.dlss5 && typeof g.dlss5 === 'object' && !Array.isArray(g.dlss5)
      ? (g.dlss5 as Record<string, unknown>)
      : {};

  const overrideStack: Dlss5StackId =
    typeof rawDlss5.overrideStack === 'string' &&
    Object.prototype.hasOwnProperty.call(DLSS5_MOD_STACKS, rawDlss5.overrideStack)
      ? (rawDlss5.overrideStack as Dlss5StackId)
      : guidance.recommendedStacks[0];

  const upscalerMode: UpscalerMode =
    typeof rawDlss5.upscalerMode === 'string' &&
    VALID_UPSCALERS.has(rawDlss5.upscalerMode as UpscalerMode)
      ? (rawDlss5.upscalerMode as UpscalerMode)
      : 'DLSS Balanced';

  const neuralModelScale: NeuralModelScale =
    typeof rawDlss5.neuralModelScale === 'number' &&
    VALID_NEURAL_SCALES.has(rawDlss5.neuralModelScale as NeuralModelScale)
      ? (rawDlss5.neuralModelScale as NeuralModelScale)
      : 85;

  const nexus222FgMode: Nexus222FgMode =
    typeof rawDlss5.nexus222FgMode === 'string' &&
    VALID_FG_MODES.has(rawDlss5.nexus222FgMode as Nexus222FgMode)
      ? (rawDlss5.nexus222FgMode as Nexus222FgMode)
      : 'off';

  const nexus222PerfProfile: GameDlss5Settings['nexus222PerfProfile'] =
    typeof rawDlss5.nexus222PerfProfile === 'string' &&
    VALID_PERF_PROFILES.has(
      rawDlss5.nexus222PerfProfile as GameDlss5Settings['nexus222PerfProfile'],
    )
      ? (rawDlss5.nexus222PerfProfile as GameDlss5Settings['nexus222PerfProfile'])
      : 'Balanced Pacing';

  const multiplayerOverrideUnlocked = Boolean(rawDlss5.multiplayerOverrideUnlocked);
  const installed = Boolean(rawDlss5.installed) && (!isMultiplayer || multiplayerOverrideUnlocked);
  const enabled = Boolean(rawDlss5.enabled) && (!isMultiplayer || multiplayerOverrideUnlocked);

  const installStatus =
    typeof rawDlss5.installStatus === 'string' &&
    VALID_INSTALL_STATUSES.has(rawDlss5.installStatus as Dlss5InstallStatus)
      ? (rawDlss5.installStatus as Dlss5InstallStatus)
      : undefined;

  const dlss5: GameDlss5Settings = {
    enabled,
    installed,
    selectedDlssSrVersion:
      typeof rawDlss5.selectedDlssSrVersion === 'string' && rawDlss5.selectedDlssSrVersion.trim()
        ? rawDlss5.selectedDlssSrVersion.trim()
        : '310.9.1.0',
    selectedDlssFgVersion:
      typeof rawDlss5.selectedDlssFgVersion === 'string' && rawDlss5.selectedDlssFgVersion.trim()
        ? rawDlss5.selectedDlssFgVersion.trim()
        : '310.9.1.0',
    selectedDlssNeuralVersion:
      typeof rawDlss5.selectedDlssNeuralVersion === 'string' &&
      rawDlss5.selectedDlssNeuralVersion.trim()
        ? rawDlss5.selectedDlssNeuralVersion.trim()
        : '5.1.0.2',
    overrideStack,
    upscalerMode,
    neuralModelScale,
    nexus222FgMode,
    nexus222PerfProfile,
    disableInGameMsaaConfirmed:
      typeof rawDlss5.disableInGameMsaaConfirmed === 'boolean'
        ? rawDlss5.disableInGameMsaaConfirmed
        : true,
    multiplayerOverrideUnlocked,
    installedFiles: filterStringArray(rawDlss5.installedFiles),
    originalStateBackedUp: Boolean(rawDlss5.originalStateBackedUp),
    restoredToOriginalAt:
      typeof rawDlss5.restoredToOriginalAt === 'string'
        ? rawDlss5.restoredToOriginalAt
        : undefined,
    installStatus,
    detectedStackLabel:
      typeof rawDlss5.detectedStackLabel === 'string'
        ? rawDlss5.detectedStackLabel
        : undefined,
    missingFiles: filterStringArray(rawDlss5.missingFiles),
    changedFiles: filterStringArray(rawDlss5.changedFiles),
    inGameHotkeys: filterStringArray(rawDlss5.inGameHotkeys),
    modLoadedStatus:
      typeof rawDlss5.modLoadedStatus === 'string' &&
      VALID_MOD_LOADED_STATUSES.has(rawDlss5.modLoadedStatus as ModLoadedStatus)
        ? (rawDlss5.modLoadedStatus as ModLoadedStatus)
        : undefined,
    modLoadedDetail:
      typeof rawDlss5.modLoadedDetail === 'string' && rawDlss5.modLoadedDetail.trim()
        ? rawDlss5.modLoadedDetail.trim()
        : undefined,
    neuralVerifiedStatus:
      typeof rawDlss5.neuralVerifiedStatus === 'string' &&
      VALID_NEURAL_STATUSES.has(rawDlss5.neuralVerifiedStatus as NeuralVerifiedStatus)
        ? (rawDlss5.neuralVerifiedStatus as NeuralVerifiedStatus)
        : undefined,
    neuralVerifiedDetail:
      typeof rawDlss5.neuralVerifiedDetail === 'string' && rawDlss5.neuralVerifiedDetail.trim()
        ? rawDlss5.neuralVerifiedDetail.trim()
        : undefined,
    lastVerifiedAt:
      typeof rawDlss5.lastVerifiedAt === 'string' && rawDlss5.lastVerifiedAt.trim()
        ? rawDlss5.lastVerifiedAt.trim()
        : undefined,
    lastError:
      typeof rawDlss5.lastError === 'string' && rawDlss5.lastError.trim()
        ? rawDlss5.lastError.trim()
        : undefined,
  };

  const rawDetectedDlss =
    g.detectedDlssVersions &&
    typeof g.detectedDlssVersions === 'object' &&
    !Array.isArray(g.detectedDlssVersions)
      ? (g.detectedDlssVersions as Record<string, unknown>)
      : null;

  const detectedDlssVersions: DetectedDlssVersions | undefined = rawDetectedDlss
    ? {
        srVersion:
          typeof rawDetectedDlss.srVersion === 'string' && rawDetectedDlss.srVersion.trim()
            ? rawDetectedDlss.srVersion.trim()
            : undefined,
        fgVersion:
          typeof rawDetectedDlss.fgVersion === 'string' && rawDetectedDlss.fgVersion.trim()
            ? rawDetectedDlss.fgVersion.trim()
            : undefined,
        rrVersion:
          typeof rawDetectedDlss.rrVersion === 'string' && rawDetectedDlss.rrVersion.trim()
            ? rawDetectedDlss.rrVersion.trim()
            : undefined,
        srPath:
          typeof rawDetectedDlss.srPath === 'string' && rawDetectedDlss.srPath.trim()
            ? rawDetectedDlss.srPath.trim()
            : undefined,
        fgPath:
          typeof rawDetectedDlss.fgPath === 'string' && rawDetectedDlss.fgPath.trim()
            ? rawDetectedDlss.fgPath.trim()
            : undefined,
        rrPath:
          typeof rawDetectedDlss.rrPath === 'string' && rawDetectedDlss.rrPath.trim()
            ? rawDetectedDlss.rrPath.trim()
            : undefined,
        hasSwappedBackup: Boolean(rawDetectedDlss.hasSwappedBackup),
      }
    : undefined;

  return {
    id,
    title,
    executable,
    installPath: installPath || '.',
    launcher,
    steamAppId:
      typeof g.steamAppId === 'string' && g.steamAppId.trim() ? g.steamAppId.trim() : undefined,
    customArtworkUrl:
      typeof g.customArtworkUrl === 'string' && g.customArtworkUrl.trim()
        ? g.customArtworkUrl.trim()
        : undefined,
    artworkPalette,
    titleAccent,
    api,
    exeArchitecture:
      g.exeArchitecture === 'x64' || g.exeArchitecture === 'x86'
        ? g.exeArchitecture
        : undefined,
    hasNativeDlss,
    isMultiplayer,
    antiCheatName:
      typeof g.antiCheatName === 'string' && g.antiCheatName.trim()
        ? g.antiCheatName.trim()
        : undefined,
    genre:
      typeof g.genre === 'string' && g.genre.trim() ? g.genre.trim() : 'PC Game',
    driverOverrides,
    dlss5,
    detectedDlssVersions,
    lastModified:
      typeof g.lastModified === 'string' && g.lastModified.trim()
        ? g.lastModified.trim()
        : '2026-12-01 00:00',
  };
}

function sanitizeDlssCatalog(
  raw: unknown,
  defaults: DlssVersionRecord[],
): DlssVersionRecord[] {
  if (!Array.isArray(raw) || raw.length === 0) return defaults;
  const valid: DlssVersionRecord[] = [];
  for (const item of raw) {
    if (!item || typeof item !== 'object') continue;
    const rec = item as Record<string, unknown>;
    if (typeof rec.version !== 'string' || !rec.version.trim()) continue;
    const kind: DlssDllKind =
      typeof rec.kind === 'string' && VALID_DLSS_KINDS.has(rec.kind as DlssDllKind)
        ? (rec.kind as DlssDllKind)
        : 'dlss_sr';
    const entryId =
      typeof rec.id === 'string' && rec.id.trim()
        ? rec.id
        : `dlss_${kind}_${rec.version.replace(/[^a-z0-9]/gi, '_')}`;
    const rawBin = typeof rec.binaryName === 'string' ? rec.binaryName.trim() : '';
    // Normalize any stale Linux demo archive names from pre-v0.5.0 cache entries
    const binaryName =
      !rawBin || rawBin.toLowerCase().includes('linux')
        ? kind === 'dlss5_neural'
          ? 'nvngx_dlssnr.dll'
          : kind === 'dlss_fg'
            ? 'nvngx_dlssg.dll'
            : kind === 'dlss_rr'
              ? 'nvngx_dlssd.dll'
              : 'nvngx_dlss.dll'
        : rawBin;

    valid.push({
      id: entryId,
      kind,
      binaryName,
      version: rec.version,
      architectureLabel:
        typeof rec.architectureLabel === 'string' && rec.architectureLabel.trim()
          ? rec.architectureLabel
          : 'NVIDIA DLSS SDK Release',
      releaseDate:
        typeof rec.releaseDate === 'string' && rec.releaseDate.trim()
          ? rec.releaseDate
          : '2026-10-16',
      sizeMb:
        typeof rec.sizeMb === 'number' && Number.isFinite(rec.sizeMb) && rec.sizeMb > 0
          ? rec.sizeMb
          : 48.0,
      sha256Prefix:
        typeof rec.sha256Prefix === 'string' && rec.sha256Prefix.trim()
          ? rec.sha256Prefix
          : 'verified',
      sourceUrl: typeof rec.sourceUrl === 'string' ? rec.sourceUrl : undefined,
      cachedLocally: Boolean(rec.cachedLocally),
      isLatestOnline: Boolean(rec.isLatestOnline),
      isNewRelease: Boolean(rec.isNewRelease),
      changelog: typeof rec.changelog === 'string' ? rec.changelog : '',
    });
  }
  return valid.length > 0 ? valid : defaults;
}

export function sanitizeHydratedState(
  raw: unknown,
  defaults: AppState,
  options?: { forceSkipOnboarding?: boolean },
): AppState {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) {
    return options?.forceSkipOnboarding
      ? { ...defaults, onboardingCompleted: true }
      : defaults;
  }

  const parsed = raw as Record<string, unknown>;

  const sanitizedGames = Array.isArray(parsed.games)
    ? deduplicateAndDisambiguateGames(
        parsed.games
          .map((item) => sanitizeGameProfile(item))
          .filter((item): item is GameProfile => item !== null),
      )
    : defaults.games;

  const sanitizedFolders: ScanFolderEntry[] =
    Array.isArray(parsed.scanFolders) && parsed.scanFolders.length > 0
      ? parsed.scanFolders
          .filter(
            (f): f is Record<string, unknown> =>
              Boolean(f && typeof f === 'object' && typeof (f as { path?: unknown }).path === 'string'),
          )
          .map((f, idx) => ({
            id: typeof f.id === 'string' && f.id ? f.id : `scan_folder_${idx}`,
            launcher:
              typeof f.launcher === 'string' && VALID_LAUNCHERS.has(f.launcher as LauncherName)
                ? (f.launcher as LauncherName)
                : 'Custom',
            path: String(f.path).trim(),
            enabled: typeof f.enabled === 'boolean' ? f.enabled : true,
            detectedTitles:
              typeof f.detectedTitles === 'number' && Number.isFinite(f.detectedTitles)
                ? f.detectedTitles
                : 0,
            existsOnDisk: typeof f.existsOnDisk === 'boolean' ? f.existsOnDisk : undefined,
          }))
          .filter((f) => f.path.length > 0)
      : defaults.scanFolders;

  const sanitizedDeps: ModDependencyRecord[] =
    Array.isArray(parsed.dependencies) &&
    parsed.dependencies.length >= INITIAL_DEPENDENCIES.length &&
    parsed.dependencies.every(
      (d) =>
        d &&
        typeof d === 'object' &&
        typeof (d as { id?: unknown }).id === 'string' &&
        typeof (d as { githubRepo?: unknown }).githubRepo === 'string',
    )
      ? (parsed.dependencies as ModDependencyRecord[])
      : defaults.dependencies;

  const nextSelectedGameId =
    defaults.selectedGameId && sanitizedGames.some((g) => g.id === defaults.selectedGameId)
      ? defaults.selectedGameId
      : null;

  return {
    ...defaults,
    selectedGameId: nextSelectedGameId,
    onboardingCompleted:
      Boolean(options?.forceSkipOnboarding) ||
      (typeof parsed.onboardingCompleted === 'boolean'
        ? parsed.onboardingCompleted
        : defaults.onboardingCompleted),
    theme: parsed.theme === 'light' ? 'light' : parsed.theme === 'dark' ? 'dark' : defaults.theme,
    darkVariant:
      parsed.darkVariant === 'obsidian' ||
      parsed.darkVariant === 'slate' ||
      parsed.darkVariant === 'graphite' ||
      parsed.darkVariant === 'acrylic_dark'
        ? parsed.darkVariant
        : defaults.darkVariant,
    aeroEffect:
      parsed.aeroEffect === 'off' ||
      parsed.aeroEffect === 'subtle' ||
      parsed.aeroEffect === 'mica' ||
      parsed.aeroEffect === 'acrylic'
        ? parsed.aeroEffect
        : defaults.aeroEffect,
    dpiMode:
      parsed.dpiMode === 'auto' ||
      parsed.dpiMode === 100 ||
      parsed.dpiMode === 125 ||
      parsed.dpiMode === 150 ||
      parsed.dpiMode === 175 ||
      parsed.dpiMode === 200
        ? parsed.dpiMode
        : defaults.dpiMode,
    viewComplexity:
      parsed.viewComplexity === 'advanced'
        ? 'advanced'
        : parsed.viewComplexity === 'basic'
          ? 'basic'
          : defaults.viewComplexity,
    libraryLayout:
      parsed.libraryLayout === 'grid' ||
      parsed.libraryLayout === 'list' ||
      parsed.libraryLayout === 'detailed'
        ? parsed.libraryLayout
        : defaults.libraryLayout,
    librarySort:
      typeof parsed.librarySort === 'string' &&
      VALID_LIBRARY_SORTS.has(parsed.librarySort as LibrarySortBy)
        ? (parsed.librarySort as LibrarySortBy)
        : defaults.librarySort,
    libraryDlssFilter:
      typeof parsed.libraryDlssFilter === 'boolean'
        ? parsed.libraryDlssFilter
        : defaults.libraryDlssFilter,
    gridDensity:
      parsed.gridDensity === 'comfortable' ||
      parsed.gridDensity === 'compact' ||
      parsed.gridDensity === 'dense'
        ? parsed.gridDensity
        : defaults.gridDensity,
    workspaceWidth:
      parsed.workspaceWidth === 'contained' ||
      parsed.workspaceWidth === 'wide' ||
      parsed.workspaceWidth === 'full'
        ? parsed.workspaceWidth
        : defaults.workspaceWidth,
    selectedGpuId:
      RTX_GPU_DATABASE.find((g) => g.id === parsed.selectedGpuId)?.id ?? defaults.selectedGpuId,
    selectedGpuIndex:
      typeof parsed.selectedGpuIndex === 'number' &&
      Number.isInteger(parsed.selectedGpuIndex) &&
      parsed.selectedGpuIndex >= 0 &&
      parsed.selectedGpuIndex < 16
        ? parsed.selectedGpuIndex
        : defaults.selectedGpuIndex,
    detectedGpuAdapterName:
      typeof parsed.detectedGpuAdapterName === 'string' && parsed.detectedGpuAdapterName.trim()
        ? parsed.detectedGpuAdapterName.trim()
        : defaults.detectedGpuAdapterName,
    detectedGpuVramGb:
      typeof parsed.detectedGpuVramGb === 'number' &&
      Number.isFinite(parsed.detectedGpuVramGb) &&
      parsed.detectedGpuVramGb > 0
        ? Math.round(parsed.detectedGpuVramGb * 10) / 10
        : defaults.detectedGpuVramGb,
    gpuPresetOptionalEnabled:
      typeof parsed.gpuPresetOptionalEnabled === 'boolean'
        ? parsed.gpuPresetOptionalEnabled
        : defaults.gpuPresetOptionalEnabled,
    distributionMode:
      parsed.distributionMode === 'installer'
        ? 'installer'
        : parsed.distributionMode === 'portable'
          ? 'portable'
          : defaults.distributionMode,
    showDlssOverlay:
      typeof parsed.showDlssOverlay === 'boolean'
        ? parsed.showDlssOverlay
        : defaults.showDlssOverlay,
    showPerfOverlay:
      typeof parsed.showPerfOverlay === 'boolean'
        ? parsed.showPerfOverlay
        : defaults.showPerfOverlay,
    detachedHudOpen: false,
    weeklyDlssAutoUpdate:
      typeof parsed.weeklyDlssAutoUpdate === 'boolean'
        ? parsed.weeklyDlssAutoUpdate
        : defaults.weeklyDlssAutoUpdate,
    lastDlssCheckEpochMs:
      typeof parsed.lastDlssCheckEpochMs === 'number' &&
      Number.isFinite(parsed.lastDlssCheckEpochMs)
        ? parsed.lastDlssCheckEpochMs
        : defaults.lastDlssCheckEpochMs,
    lastDlssRepoCheck:
      typeof parsed.lastDlssRepoCheck === 'string' && parsed.lastDlssRepoCheck.trim()
        ? parsed.lastDlssRepoCheck
        : defaults.lastDlssRepoCheck,
    games: sanitizedGames,
    lastRemovedGame: null,
    dlssCatalog: sanitizeDlssCatalog(parsed.dlssCatalog, defaults.dlssCatalog),
    dependencies: sanitizedDeps,
    scanFolders: sanitizedFolders.length > 0 ? sanitizedFolders : defaults.scanFolders,
    monitorRefreshRateHz:
      typeof parsed.monitorRefreshRateHz === 'number' &&
      Number.isFinite(parsed.monitorRefreshRateHz) &&
      parsed.monitorRefreshRateHz >= 33 &&
      parsed.monitorRefreshRateHz <= 540
        ? Math.round(parsed.monitorRefreshRateHz)
        : defaults.monitorRefreshRateHz,
    profileRegistryUrls: Array.isArray(parsed.profileRegistryUrls)
      ? Array.from(
          new Set(
            parsed.profileRegistryUrls
              .filter((u): u is string => typeof u === 'string')
              .map((u) => validateClientRegistryUrl(u))
              .filter((r): r is { ok: true; url: string } => r.ok)
              .map((r) => r.url),
          ),
        )
      : defaults.profileRegistryUrls,
    profileBackupsPreview: defaults.profileBackupsPreview,
  };
}

export function appReducer(state: AppState, action: AppAction): AppState {
  switch (action.type) {
    case 'SET_NAV':
      return {
        ...state,
        activeNav: action.nav,
      };

    case 'OPEN_GAME_PAGE':
      return {
        ...state,
        activeNav:
          state.activeNav === 'library' || state.activeNav === 'presets'
            ? state.activeNav
            : 'library',
        selectedGameId: action.gameId,
        activeGameTab: action.initialTab ?? state.activeGameTab,
      };

    case 'CLOSE_GAME_PAGE':
      return {
        ...state,
        selectedGameId: null,
      };

    case 'SET_GAME_TAB':
      return {
        ...state,
        activeGameTab: action.tab,
      };

    case 'SET_SETTINGS_CATEGORY':
      return {
        ...state,
        activeNav: 'settings',
        activeSettingsCategory: action.category,
      };

    case 'COMPLETE_ONBOARDING':
      return {
        ...state,
        onboardingCompleted: true,
      };

    case 'OPEN_ONBOARDING':
      return {
        ...state,
        onboardingCompleted: false,
      };

    case 'SET_LIBRARY_LAYOUT':
      return { ...state, libraryLayout: action.layout };

    case 'SET_GRID_DENSITY':
      return { ...state, gridDensity: action.density };

    case 'SET_WORKSPACE_WIDTH':
      return { ...state, workspaceWidth: action.width };

    case 'SET_LIBRARY_SEARCH':
      return { ...state, librarySearch: action.query };

    case 'SET_LIBRARY_LAUNCHER':
      return { ...state, libraryLauncherFilter: action.launcher };

    case 'SET_LIBRARY_API':
      return { ...state, libraryApiFilter: action.api };

    case 'SET_LIBRARY_DLSS_FILTER':
      return { ...state, libraryDlssFilter: action.enabled };

    case 'SET_LIBRARY_SORT':
      return { ...state, librarySort: action.sort };

    case 'SET_THEME':
      return { ...state, theme: action.theme };

    case 'SET_DARK_VARIANT':
      return {
        ...state,
        darkVariant: action.variant,
        aeroEffect:
          action.variant === 'acrylic_dark' && state.aeroEffect === 'off'
            ? 'acrylic'
            : state.aeroEffect,
      };

    case 'SET_AERO_EFFECT':
      return { ...state, aeroEffect: action.effect };

    case 'SET_DPI_MODE':
      return { ...state, dpiMode: action.dpiMode };

    case 'SET_VIEW_COMPLEXITY':
      return { ...state, viewComplexity: action.complexity };

    case 'SET_SELECTED_GPU':
      return {
        ...state,
        selectedGpuId: action.gpuId,
        detectedGpuAdapterName:
          action.detectedAdapterName ?? state.detectedGpuAdapterName,
        detectedGpuVramGb:
          action.detectedVramGb !== undefined
            ? action.detectedVramGb
            : state.detectedGpuVramGb,
      };

    case 'SET_SELECTED_GPU_INDEX':
      return {
        ...state,
        selectedGpuIndex:
          Number.isInteger(action.gpuIndex) && action.gpuIndex >= 0 ? action.gpuIndex : 0,
      };

    case 'SET_GPU_PRESET_OPTIONAL':
      return { ...state, gpuPresetOptionalEnabled: action.enabled };

    case 'SET_DISTRIBUTION_MODE':
      return { ...state, distributionMode: action.mode };

    case 'SET_SHOW_DLSS_OVERLAY':
      return { ...state, showDlssOverlay: action.visible };

    case 'SET_SHOW_PERF_OVERLAY':
      return { ...state, showPerfOverlay: action.visible };

    case 'SET_DETACHED_HUD_OPEN':
      return { ...state, detachedHudOpen: action.open };

    case 'SET_WEEKLY_DLSS_AUTO_UPDATE':
      return { ...state, weeklyDlssAutoUpdate: action.enabled };

    case 'UPDATE_GAME_DRIVER_SETTING': {
      return {
        ...state,
        games: state.games.map((g) => {
          if (g.id !== action.gameId) return g;
          const nextOverrides = { ...g.driverOverrides };
          if (action.value === action.defaultVal) {
            delete nextOverrides[action.paramId];
          } else {
            nextOverrides[action.paramId] = action.value;
          }
          return {
            ...g,
            driverOverrides: nextOverrides,
            lastModified: action.timestamp,
          };
        }),
      };
    }

    case 'RESET_GAME_DRIVER_SETTINGS': {
      return {
        ...state,
        games: state.games.map((g) =>
          g.id === action.gameId
            ? { ...g, driverOverrides: {}, lastModified: action.timestamp }
            : g,
        ),
      };
    }

    case 'IMPORT_GAME_DRIVER_OVERRIDES': {
      return {
        ...state,
        games: state.games.map((g) =>
          g.id === action.gameId
            ? {
                ...g,
                driverOverrides: { ...g.driverOverrides, ...action.overrides },
                lastModified: action.timestamp,
              }
            : g,
        ),
      };
    }

    case 'UPDATE_GAME_DLSS5': {
      return {
        ...state,
        games: state.games.map((g) => {
          if (g.id !== action.gameId) return g;
          const nextDlss5 = { ...g.dlss5, ...action.patch };
          if (g.isMultiplayer && !nextDlss5.multiplayerOverrideUnlocked) {
            nextDlss5.enabled = false;
            nextDlss5.installed = false;
          }
          const hasRealDiskVerification =
            nextDlss5.installStatus === 'verified' ||
            nextDlss5.installStatus === 'external_detected';
          if (nextDlss5.installed && !hasRealDiskVerification && !action.patch.installedFiles) {
            nextDlss5.installedFiles = buildInstalledFilesManifest(
              nextDlss5.overrideStack,
              nextDlss5.selectedDlssSrVersion,
              nextDlss5.selectedDlssNeuralVersion,
            );
          }
          return {
            ...g,
            dlss5: nextDlss5,
            lastModified: action.timestamp,
          };
        }),
      };
    }

    case 'INSTALL_GAME_DLSS5': {
      return {
        ...state,
        games: state.games.map((g) => {
          if (g.id !== action.gameId) return g;
          if (g.isMultiplayer && !g.dlss5.multiplayerOverrideUnlocked) {
            return g;
          }
          // Verify all required stack dependencies are present
          const missing = getMissingStackDependencies(
            g.dlss5.overrideStack,
            state.dependencies,
          );
          if (missing.length > 0) {
            return g;
          }
          const files = buildInstalledFilesManifest(
            g.dlss5.overrideStack,
            g.dlss5.selectedDlssSrVersion,
            g.dlss5.selectedDlssNeuralVersion,
          );
          return {
            ...g,
            dlss5: {
              ...g.dlss5,
              installed: true,
              enabled: true,
              installedFiles: files,
              originalStateBackedUp: g.hasNativeDlss,
              restoredToOriginalAt: undefined,
              installStatus: 'verified',
              missingFiles: [],
              changedFiles: [],
              modLoadedStatus: 'not_verified',
              modLoadedDetail: 'No runtime log from last launch',
              neuralVerifiedStatus: 'not_verified',
              neuralVerifiedDetail: 'Launch game to generate runtime log proof',
              lastVerifiedAt: action.timestamp,
              lastError: undefined,
              inGameHotkeys: [
                'Alt + C — Open DLSS 5 Live Tuning Menu',
                'Home — Open ReShade Overlay & Depth Buffer View',
                'Insert — Open OptiScaler Upscaler & Neural Menu',
              ],
            },
            lastModified: action.timestamp,
          };
        }),
      };
    }

    case 'UNINSTALL_GAME_DLSS5': {
      return {
        ...state,
        games: state.games.map((g) => {
          if (g.id !== action.gameId) return g;
          return {
            ...g,
            driverOverrides: action.resetDriverDrs ? {} : g.driverOverrides,
            dlss5: {
              ...uninstallAndRestoreOriginalDlss5(g.dlss5, action.timestamp),
              installStatus: 'not_installed',
              detectedStackLabel: undefined,
              missingFiles: [],
              changedFiles: [],
              inGameHotkeys: [],
              modLoadedStatus: 'not_verified',
              modLoadedDetail: undefined,
              neuralVerifiedStatus: 'not_verified',
              neuralVerifiedDetail: undefined,
              lastError: undefined,
            },
            lastModified: action.timestamp,
          };
        }),
      };
    }

    case 'APPLY_GPU_OPTIMAL_DLSS5': {
      const gpu =
        RTX_GPU_DATABASE.find((item) => item.id === state.selectedGpuId) ??
        RTX_GPU_DATABASE[1];

      return {
        ...state,
        games: state.games.map((g) => {
          if (g.id !== action.gameId) return g;
          const guidance = getApiStackGuidance(g.api, g.hasNativeDlss);
          const nextStack = guidance.recommendedStacks[0];

          return {
            ...g,
            dlss5: {
              ...g.dlss5,
              overrideStack: nextStack,
              upscalerMode: state.gpuPresetOptionalEnabled
                ? gpu.recommendedUpscaler
                : g.dlss5.upscalerMode,
              neuralModelScale: state.gpuPresetOptionalEnabled
                ? gpu.recommendedNeuralScale
                : g.dlss5.neuralModelScale,
              nexus222FgMode: state.gpuPresetOptionalEnabled
                ? gpu.recommendedFgProfile
                : g.dlss5.nexus222FgMode,
              disableInGameMsaaConfirmed: true,
            },
            driverOverrides: guidance.requiresDisableMsaa
              ? {
                  ...g.driverOverrides,
                  aa_mode_selector: 'override',
                  aa_setting_samples: 'none',
                }
              : g.driverOverrides,
            lastModified: action.timestamp,
          };
        }),
      };
    }

    case 'UPDATE_GAME_CUSTOMIZATION': {
      return {
        ...state,
        games: state.games.map((g) =>
          g.id === action.gameId
            ? {
                ...g,
                customArtworkUrl:
                  action.customArtworkUrl !== undefined
                    ? action.customArtworkUrl
                    : g.customArtworkUrl,
                steamAppId:
                  action.steamAppId !== undefined ? action.steamAppId : g.steamAppId,
                titleAccent:
                  action.titleAccent !== undefined ? action.titleAccent : g.titleAccent,
                lastModified: action.timestamp,
              }
            : g,
        ),
      };
    }

    case 'SET_GAME_DLSS_VERSIONS': {
      return {
        ...state,
        games: state.games.map((g) =>
          g.id === action.gameId
            ? {
                ...g,
                detectedDlssVersions: action.versions,
                lastModified: action.timestamp ?? g.lastModified,
              }
            : g,
        ),
      };
    }

    case 'SYNC_ONLINE_PRESET': {
      const targetExeLower = action.preset.targetExecutable.toLowerCase();
      return {
        ...state,
        games: state.games.map((g) => {
          if (g.executable.toLowerCase() !== targetExeLower) return g;
          const nextDlss5 = action.preset.dlss5Patch
            ? { ...g.dlss5, ...action.preset.dlss5Patch }
            : g.dlss5;
          if (g.isMultiplayer && !nextDlss5.multiplayerOverrideUnlocked) {
            nextDlss5.enabled = false;
            nextDlss5.installed = false;
          }
          if (nextDlss5.installed) {
            nextDlss5.installedFiles = buildInstalledFilesManifest(
              nextDlss5.overrideStack,
              nextDlss5.selectedDlssSrVersion,
              nextDlss5.selectedDlssNeuralVersion,
            );
          }
          return {
            ...g,
            driverOverrides: { ...g.driverOverrides, ...action.preset.driverOverrides },
            dlss5: nextDlss5,
            lastModified: action.timestamp,
          };
        }),
      };
    }

    case 'TOGGLE_CACHE_DLSS_VERSION': {
      return {
        ...state,
        dlssCatalog: state.dlssCatalog.map((v) =>
          v.id === action.versionId ? { ...v, cachedLocally: action.cached } : v,
        ),
      };
    }

    case 'CHECK_ONLINE_DLSS_UPDATES': {
      const upstream = [
        ...(action.extraFetched ?? []),
        ...UPSTREAM_NEW_DLSS_RELEASES,
      ];
      const { merged, newlyDiscoveredCount } = mergeOnlineDlssCatalog(
        state.dlssCatalog,
        upstream,
      );
      return {
        ...state,
        dlssCatalog: merged,
        lastDlssRepoCheck: action.timestamp,
        lastDlssCheckEpochMs: action.epochMs,
        newlyFoundDlssCount: newlyDiscoveredCount,
      };
    }

    case 'UPDATE_DLSS_VERSIONS_NON_DESTRUCTIVE': {
      const result = updateGamesDlssVersionsNonDestructively(
        state.games,
        state.dlssCatalog,
        {
          targetGameId: action.targetGameId,
          timestamp: action.timestamp,
        },
      );
      return {
        ...state,
        dlssCatalog: result.updatedCatalog,
        games: result.updatedGames,
        newlyFoundDlssCount: action.targetGameId ? state.newlyFoundDlssCount : 0,
        lastDlssUpdatedProfilesCount: result.replacedCount,
      };
    }

    case 'SET_DEPENDENCY_INSTALLED': {
      return {
        ...state,
        dependencies: state.dependencies.map((dep) =>
          dep.id === action.dependencyId
            ? { ...dep, installed: action.installed }
            : dep,
        ),
      };
    }

    case 'INSTALL_ALL_DEPENDENCIES': {
      return {
        ...state,
        dependencies: state.dependencies.map((dep) => ({
          ...dep,
          installed: true,
        })),
      };
    }

    case 'SYNC_UPSTREAM_DEPENDENCIES': {
      return {
        ...state,
        dependencies: applyUpstreamGithubReleaseTags(
          state.dependencies,
          action.resolvedTagsByRepo,
          action.timestamp,
          { markMatchedInstalled: action.markMatchedInstalled },
        ),
      };
    }

    case 'ADD_SCAN_FOLDER': {
      const normalized = action.path.trim().toLowerCase();
      if (state.scanFolders.some((f) => f.path.trim().toLowerCase() === normalized)) {
        return state;
      }
      const newEntry: ScanFolderEntry = {
        id: `scan_${Date.now()}`,
        launcher: action.launcher,
        path: action.path.trim(),
        enabled: true,
        detectedTitles: 0,
        existsOnDisk: true,
      };
      return {
        ...state,
        scanFolders: [...state.scanFolders, newEntry],
      };
    }

    case 'REMOVE_SCAN_FOLDER': {
      return {
        ...state,
        scanFolders: state.scanFolders.filter((f) => f.id !== action.folderId),
      };
    }

    case 'SET_SCAN_FOLDERS': {
      return {
        ...state,
        scanFolders: action.folders,
      };
    }

    case 'TOGGLE_SCAN_FOLDER': {
      return {
        ...state,
        scanFolders: state.scanFolders.map((f) =>
          f.id === action.folderId ? { ...f, enabled: !f.enabled } : f,
        ),
      };
    }

    case 'MERGE_SCANNED_GAMES': {
      // Preserve existing user DRS overrides, custom artwork, and DLSS 5 preferences for already-known games,
      // while refreshing real on-disk PE architecture and DLSS 5 verification state!
      const scannedByKey = new Map(
        action.scannedGames.map((g) => [normalizeInstallKey(g.installPath, g.executable), g]),
      );
      const seenKeys = new Set<string>();
      const nextGames: GameProfile[] = state.games.map((existing) => {
        const key = normalizeInstallKey(existing.installPath, existing.executable);
        seenKeys.add(key);
        const fresh = scannedByKey.get(key);
        if (!fresh) return existing;
        const nextInstalled = fresh.dlss5.installed;
        return {
          ...existing,
          exeArchitecture: fresh.exeArchitecture ?? existing.exeArchitecture,
          steamAppId: existing.steamAppId ?? fresh.steamAppId,
          detectedDlssVersions:
            fresh.detectedDlssVersions ?? existing.detectedDlssVersions,
          dlss5: {
            ...existing.dlss5,
            installed: nextInstalled,
            enabled: nextInstalled ? existing.dlss5.enabled || true : false,
            installedFiles: fresh.dlss5.installedFiles,
            originalStateBackedUp: fresh.dlss5.originalStateBackedUp,
            installStatus: fresh.dlss5.installStatus,
            detectedStackLabel: fresh.dlss5.detectedStackLabel,
            missingFiles: fresh.dlss5.missingFiles ?? existing.dlss5.missingFiles,
            changedFiles: fresh.dlss5.changedFiles ?? existing.dlss5.changedFiles,
            modLoadedStatus: fresh.dlss5.modLoadedStatus ?? existing.dlss5.modLoadedStatus,
            modLoadedDetail: fresh.dlss5.modLoadedDetail ?? existing.dlss5.modLoadedDetail,
            neuralVerifiedStatus:
              fresh.dlss5.neuralVerifiedStatus ?? existing.dlss5.neuralVerifiedStatus,
            neuralVerifiedDetail:
              fresh.dlss5.neuralVerifiedDetail ?? existing.dlss5.neuralVerifiedDetail,
          },
        };
      });

      let addedCount = 0;
      for (const candidate of action.scannedGames) {
        const key = normalizeInstallKey(candidate.installPath, candidate.executable);
        if (!seenKeys.has(key)) {
          nextGames.push({ ...candidate, lastModified: action.timestamp });
          seenKeys.add(key);
          addedCount += 1;
        }
      }

      const uniqueSortedGames = deduplicateAndDisambiguateGames(nextGames).sort((a, b) =>
        a.title.localeCompare(b.title),
      );

      return {
        ...state,
        games: uniqueSortedGames,
        scanFolders: state.scanFolders.map((folder) =>
          action.folderCounts[folder.id] !== undefined
            ? { ...folder, detectedTitles: action.folderCounts[folder.id] }
            : folder,
        ),
        lastScanAddedCount:
          state.lastScanAddedCount !== null && state.lastScanAddedCount > addedCount
            ? state.lastScanAddedCount
            : addedCount,
      };
    }

    case 'APPEND_STREAMED_SCAN_GAME': {
      const incomingKey = normalizeInstallKey(action.game.installPath, action.game.executable);
      const existingIdx = state.games.findIndex(
        (g) => normalizeInstallKey(g.installPath, g.executable) === incomingKey,
      );
      if (existingIdx >= 0) {
        const existing = state.games[existingIdx];
        const nextInstalled = action.game.dlss5.installed;
        const updated: GameProfile = {
          ...existing,
          exeArchitecture: action.game.exeArchitecture ?? existing.exeArchitecture,
          steamAppId: existing.steamAppId ?? action.game.steamAppId,
          detectedDlssVersions:
            action.game.detectedDlssVersions ?? existing.detectedDlssVersions,
          dlss5: {
            ...existing.dlss5,
            installed: nextInstalled,
            enabled: nextInstalled ? existing.dlss5.enabled || true : false,
            installedFiles: action.game.dlss5.installedFiles,
            originalStateBackedUp: action.game.dlss5.originalStateBackedUp,
            installStatus: action.game.dlss5.installStatus,
            detectedStackLabel: action.game.dlss5.detectedStackLabel,
            missingFiles: action.game.dlss5.missingFiles ?? existing.dlss5.missingFiles,
            changedFiles: action.game.dlss5.changedFiles ?? existing.dlss5.changedFiles,
            modLoadedStatus: action.game.dlss5.modLoadedStatus ?? existing.dlss5.modLoadedStatus,
            modLoadedDetail: action.game.dlss5.modLoadedDetail ?? existing.dlss5.modLoadedDetail,
            neuralVerifiedStatus:
              action.game.dlss5.neuralVerifiedStatus ?? existing.dlss5.neuralVerifiedStatus,
            neuralVerifiedDetail:
              action.game.dlss5.neuralVerifiedDetail ?? existing.dlss5.neuralVerifiedDetail,
          },
        };
        const copy = [...state.games];
        copy[existingIdx] = updated;
        return {
          ...state,
          games: deduplicateAndDisambiguateGames(copy),
        };
      }

      const merged = deduplicateAndDisambiguateGames([
        ...state.games,
        { ...action.game, lastModified: action.timestamp },
      ]).sort((a, b) => a.title.localeCompare(b.title));

      return {
        ...state,
        games: merged,
        lastScanAddedCount: (state.lastScanAddedCount ?? 0) + 1,
      };
    }

    case 'APPEND_STREAMED_SCAN_GAMES_BATCH': {
      if (action.games.length === 0) return state;
      const copy = [...state.games];
      const keyToIdx = new Map<string, number>();
      copy.forEach((g, idx) => {
        keyToIdx.set(normalizeInstallKey(g.installPath, g.executable), idx);
      });

      let addedCount = 0;
      for (const incoming of action.games) {
        const key = normalizeInstallKey(incoming.installPath, incoming.executable);
        const existingIdx = keyToIdx.get(key);
        if (existingIdx !== undefined) {
          const existing = copy[existingIdx];
          const nextInstalled = incoming.dlss5.installed;
          copy[existingIdx] = {
            ...existing,
            exeArchitecture: incoming.exeArchitecture ?? existing.exeArchitecture,
            steamAppId: existing.steamAppId ?? incoming.steamAppId,
            detectedDlssVersions:
              incoming.detectedDlssVersions ?? existing.detectedDlssVersions,
            dlss5: {
              ...existing.dlss5,
              installed: nextInstalled,
              enabled: nextInstalled ? existing.dlss5.enabled || true : false,
              installedFiles: incoming.dlss5.installedFiles,
              originalStateBackedUp: incoming.dlss5.originalStateBackedUp,
              installStatus: incoming.dlss5.installStatus,
              detectedStackLabel: incoming.dlss5.detectedStackLabel,
              missingFiles: incoming.dlss5.missingFiles ?? existing.dlss5.missingFiles,
              changedFiles: incoming.dlss5.changedFiles ?? existing.dlss5.changedFiles,
              modLoadedStatus: incoming.dlss5.modLoadedStatus ?? existing.dlss5.modLoadedStatus,
              modLoadedDetail: incoming.dlss5.modLoadedDetail ?? existing.dlss5.modLoadedDetail,
              neuralVerifiedStatus:
                incoming.dlss5.neuralVerifiedStatus ?? existing.dlss5.neuralVerifiedStatus,
              neuralVerifiedDetail:
                incoming.dlss5.neuralVerifiedDetail ?? existing.dlss5.neuralVerifiedDetail,
            },
          };
        } else {
          keyToIdx.set(key, copy.length);
          copy.push({ ...incoming, lastModified: action.timestamp });
          addedCount += 1;
        }
      }

      const uniqueSorted = deduplicateAndDisambiguateGames(copy).sort((a, b) =>
        a.title.localeCompare(b.title),
      );
      return {
        ...state,
        games: uniqueSorted,
        lastScanAddedCount: (state.lastScanAddedCount ?? 0) + addedCount,
      };
    }

    case 'ADD_SINGLE_GAME': {
      const key = normalizeInstallKey(action.game.installPath, action.game.executable);
      const exists = state.games.some(
        (g) => normalizeInstallKey(g.installPath, g.executable) === key,
      );
      if (exists) {
        return { ...state, lastScanAddedCount: 0 };
      }
      const nextGames = deduplicateAndDisambiguateGames([
        action.game,
        ...state.games,
      ]).sort((a, b) => a.title.localeCompare(b.title));
      return {
        ...state,
        games: nextGames,
        lastScanAddedCount: 1,
      };
    }

    case 'REMOVE_GAME': {
      const removed = state.games.find((g) => g.id === action.gameId) ?? null;
      return {
        ...state,
        games: state.games.filter((g) => g.id !== action.gameId),
        selectedGameId: state.selectedGameId === action.gameId ? null : state.selectedGameId,
        lastRemovedGame: removed ?? state.lastRemovedGame,
      };
    }

    case 'RESTORE_REMOVED_GAME': {
      if (!state.lastRemovedGame) return state;
      const targetKey = normalizeInstallKey(
        state.lastRemovedGame.installPath,
        state.lastRemovedGame.executable,
      );
      const alreadyPresent = state.games.some(
        (g) =>
          g.id === state.lastRemovedGame?.id ||
          normalizeInstallKey(g.installPath, g.executable) === targetKey,
      );
      if (alreadyPresent) {
        return { ...state, lastRemovedGame: null };
      }
      const nextGames = deduplicateAndDisambiguateGames([
        state.lastRemovedGame,
        ...state.games,
      ]).sort((a, b) => a.title.localeCompare(b.title));
      return {
        ...state,
        games: nextGames,
        lastRemovedGame: null,
      };
    }

    case 'DISMISS_REMOVED_GAME': {
      return {
        ...state,
        lastRemovedGame: null,
      };
    }

    case 'LOAD_DEMO_LIBRARY': {
      const existingIds = new Set(state.games.map((g) => g.id));
      const toAdd = INITIAL_GAMES.filter((g) => !existingIds.has(g.id));
      return {
        ...state,
        games: [...state.games, ...toAdd],
        lastScanAddedCount: toAdd.length,
      };
    }

    case 'HYDRATE_PERSISTED_STATE': {
      return sanitizeHydratedState(action.payload, state);
    }

    case 'APPLY_DISK_CACHE_INVENTORY': {
      const dlssSet = new Set(action.cachedDlssVersions.map((s) => s.toLowerCase()));
      const depSet = new Set(action.cachedDependencyIds.map((s) => s.toLowerCase()));
      return {
        ...state,
        dlssCatalog: state.dlssCatalog.map((item) => {
          const idLower = item.id.toLowerCase();
          const verSlug = item.version.replace(/\./g, '_').toLowerCase();
          let match = dlssSet.has(idLower);
          if (!match) {
            if (item.kind === 'dlss_sr') {
              match = dlssSet.has(`dlss_sr_${verSlug}`) || dlssSet.has(`dlss_gh_${verSlug}`);
            } else if (item.kind === 'dlss_fg') {
              match = dlssSet.has(`dlss_fg_${verSlug}`);
            } else if (item.kind === 'dlss_rr') {
              match = dlssSet.has(`dlss_rr_${verSlug}`);
            } else if (item.kind === 'dlss5_neural') {
              match = dlssSet.has(`dlss5_nr_${verSlug}`);
            }
          }
          return { ...item, cachedLocally: match };
        }),
        dependencies: state.dependencies.map((dep) => ({
          ...dep,
          installed: depSet.has(dep.id.toLowerCase()),
        })),
      };
    }

    case 'SET_GAME_DLSS5_DISK_STATE': {
      return {
        ...state,
        games: state.games.map((g) =>
          g.id === action.gameId
            ? {
                ...g,
                exeArchitecture: action.exeArchitecture ?? g.exeArchitecture,
                detectedDlssVersions:
                  action.detectedDlssVersions ?? g.detectedDlssVersions,
                dlss5: {
                  ...g.dlss5,
                  installed: action.installed,
                  enabled: action.installed,
                  installedFiles: action.installedFiles,
                  originalStateBackedUp: action.originalStateBackedUp,
                  restoredToOriginalAt: action.restoredToOriginalAt,
                  installStatus:
                    action.installStatus ??
                    (action.installed ? 'verified' : 'not_installed'),
                  detectedStackLabel: action.detectedStackLabel,
                  missingFiles: action.missingFiles ?? [],
                  changedFiles: action.changedFiles ?? [],
                  inGameHotkeys: action.inGameHotkeys ?? g.dlss5.inGameHotkeys,
                  modLoadedStatus: action.modLoadedStatus ?? 'not_verified',
                  modLoadedDetail: action.modLoadedDetail,
                  neuralVerifiedStatus: action.neuralVerifiedStatus ?? 'not_verified',
                  neuralVerifiedDetail: action.neuralVerifiedDetail,
                  lastVerifiedAt: action.timestamp,
                  lastError: action.lastError,
                },
                lastModified: action.timestamp,
              }
            : g,
        ),
      };
    }

    case 'SET_GAME_LAST_ERROR': {
      return {
        ...state,
        games: state.games.map((g) =>
          g.id === action.gameId
            ? {
                ...g,
                dlss5: {
                  ...g.dlss5,
                  lastError: action.error,
                },
              }
            : g,
        ),
      };
    }

    case 'RUN_GAME_SCANNER': {
      const existingExes = new Set(state.games.map((g) => g.executable.toLowerCase()));
      const enabledLaunchers = new Set(
        state.scanFolders.filter((f) => f.enabled).map((f) => f.launcher),
      );
      const hasCustomFolder = state.scanFolders.some(
        (f) => f.enabled && f.launcher === 'Custom',
      );

      const newlyDiscovered = DISCOVERABLE_SCAN_GAMES.filter((candidate) => {
        if (existingExes.has(candidate.executable.toLowerCase())) return false;
        return enabledLaunchers.has(candidate.launcher) || hasCustomFolder;
      }).map((g) => ({ ...g, lastModified: action.timestamp }));

      return {
        ...state,
        games: [...newlyDiscovered, ...state.games],
        lastScanAddedCount: newlyDiscovered.length,
      };
    }

    case 'SET_MONITOR_REFRESH_RATE': {
      const clamped = Math.max(33, Math.min(540, Math.round(action.hz || 144)));
      return {
        ...state,
        monitorRefreshRateHz: clamped,
      };
    }

    case 'ADD_PROFILE_REGISTRY_URL': {
      const check = validateClientRegistryUrl(action.url);
      if (!check.ok) return state;
      if (state.profileRegistryUrls.some((u) => u.toLowerCase() === check.url.toLowerCase())) {
        return state;
      }
      return {
        ...state,
        profileRegistryUrls: [...state.profileRegistryUrls, check.url],
      };
    }

    case 'REMOVE_PROFILE_REGISTRY_URL': {
      return {
        ...state,
        profileRegistryUrls: state.profileRegistryUrls.filter((u) => u !== action.url),
      };
    }

    case 'ADD_PREVIEW_PROFILE_BACKUP': {
      return {
        ...state,
        profileBackupsPreview: [action.entry, ...state.profileBackupsPreview].slice(0, 20),
      };
    }

    case 'REMOVE_PREVIEW_PROFILE_BACKUP': {
      return {
        ...state,
        profileBackupsPreview: state.profileBackupsPreview.filter(
          (b) => b.backupPath !== action.backupPath,
        ),
      };
    }

    default:
      return state;
  }
}
